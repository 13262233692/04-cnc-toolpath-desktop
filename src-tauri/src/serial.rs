use crate::gcode::GCodeLine;
use crate::state::{AppState, SerialCommand, SerialController, SerialStatusEvent};
use crate::{LineProgress, SerialConfig};
use serde::{Deserialize, Serialize};
use serialport::{DataBits, Parity, StopBits};
use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{command, State};
use tauri::async_runtime::JoinHandle as TauriJoinHandle;
use tokio::sync::mpsc::{channel, Receiver, Sender};

const QUEUE_CAPACITY: usize = 500;
const READ_BUFFER_SIZE: usize = 4096;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SerialPortInfo {
    pub name: String,
    pub description: Option<String>,
    pub port_type: String,
}

#[command]
pub fn list_serial_ports() -> Result<Vec<SerialPortInfo>, String> {
    let ports = serialport::available_ports().map_err(|e| format!("获取串口列表失败: {}", e))?;
    let result = ports
        .iter()
        .map(|p| SerialPortInfo {
            name: p.port_name.clone(),
            description: match &p.port_type {
                serialport::SerialPortType::UsbPort(info) => {
                    Some(format!("{} {} {:04x}:{:04x}",
                        info.manufacturer.as_deref().unwrap_or(""),
                        info.product.as_deref().unwrap_or(""),
                        info.vid,
                        info.pid
                    ))
                }
                _ => None,
            },
            port_type: match &p.port_type {
                serialport::SerialPortType::UsbPort(_) => "USB".to_string(),
                serialport::SerialPortType::PciPort => "PCI".to_string(),
                serialport::SerialPortType::BluetoothPort => "Bluetooth".to_string(),
                _ => "Unknown".to_string(),
            },
        })
        .collect();
    Ok(result)
}

#[command]
pub async fn open_serial_port(
    config: SerialConfig,
    state: State<'_, AppState>,
) -> Result<(), String> {
    ensure_worker(&state).await;

    let cmd_tx = state.serial.cmd_tx.lock().unwrap()
        .clone()
        .ok_or("串口控制器未初始化")?;

    cmd_tx.send(SerialCommand::Open {
        port_name: config.port_name,
        baud_rate: config.baud_rate,
        data_bits: config.data_bits,
        stop_bits: config.stop_bits,
        parity: config.parity,
    }).await.map_err(|e| format!("发送打开命令失败: {}", e))?;

    Ok(())
}

#[command]
pub async fn close_serial_port(state: State<'_, AppState>) -> Result<(), String> {
    let cmd_tx = state.serial.cmd_tx.lock().unwrap().clone();
    if let Some(tx) = cmd_tx {
        let _ = tx.send(SerialCommand::Close).await;
    }
    Ok(())
}

#[command]
pub async fn send_single_line(
    line: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    ensure_worker(&state).await;

    let cmd_tx = state.serial.cmd_tx.lock().unwrap()
        .clone()
        .ok_or("串口控制器未初始化")?;

    cmd_tx.send(SerialCommand::SendSingle { line })
        .await.map_err(|e| format!("发送命令失败: {}", e))?;

    Ok(())
}

#[command]
pub async fn pause_sending(state: State<'_, AppState>) -> Result<(), String> {
    let cmd_tx = state.serial.cmd_tx.lock().unwrap().clone();
    if let Some(tx) = cmd_tx {
        let _ = tx.send(SerialCommand::Pause).await;
    }
    Ok(())
}

#[command]
pub async fn resume_sending(state: State<'_, AppState>) -> Result<(), String> {
    let cmd_tx = state.serial.cmd_tx.lock().unwrap().clone();
    if let Some(tx) = cmd_tx {
        let _ = tx.send(SerialCommand::Resume).await;
    }
    Ok(())
}

#[command]
pub async fn stop_sending(state: State<'_, AppState>) -> Result<(), String> {
    let cmd_tx = state.serial.cmd_tx.lock().unwrap().clone();
    if let Some(tx) = cmd_tx {
        let _ = tx.send(SerialCommand::Stop).await;
    }
    Ok(())
}

#[command]
pub async fn send_gcode_stream(
    lines: Vec<GCodeLine>,
    _delay_ms: u64,
    start_line: usize,
    state: State<'_, AppState>,
) -> Result<(), String> {
    ensure_worker(&state).await;

    let cmd_tx = state.serial.cmd_tx.lock().unwrap()
        .clone()
        .ok_or("串口控制器未初始化")?;

    let window_size = 1usize;
    let timeout_ms = 5000u64;
    let max_retries = 3usize;

    cmd_tx.send(SerialCommand::StartStream {
        lines,
        start_line,
        window_size,
        timeout_ms,
        max_retries,
    }).await.map_err(|e| format!("启动流发送失败: {}", e))?;

    Ok(())
}

async fn ensure_worker(state: &State<'_, AppState>) {
    let mut handle_guard = state.serial.worker_handle.lock().unwrap();
    if handle_guard.is_some() {
        return;
    }

    let (cmd_tx, cmd_rx) = channel::<SerialCommand>(256);
    *state.serial.cmd_tx.lock().unwrap() = Some(cmd_tx);

    let line_sender = state.line_sender.lock().unwrap().clone();
    let status_sender = state.status_sender.lock().unwrap().clone();
    let controller = Arc::clone(&state.serial);

    let handle: TauriJoinHandle<()> = tauri::async_runtime::spawn(async move {
        serial_worker(cmd_rx, controller, line_sender, status_sender).await;
    });

    *handle_guard = Some(handle);
}

#[derive(Debug, Clone)]
enum AckType {
    Ok,
    Error,
    Other,
}

#[derive(Debug, Clone)]
struct SerialAck {
    ack_type: AckType,
    content: String,
}

#[derive(Debug, Clone)]
struct InFlightItem {
    line: GCodeLine,
    sent_at: Instant,
    retries: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum StreamState {
    Idle,
    Running,
    Paused,
}

fn flow_state_name(s: &StreamState) -> &'static str {
    match s {
        StreamState::Idle => "idle",
        StreamState::Running => "sending",
        StreamState::Paused => "paused",
    }
}

async fn serial_worker(
    mut cmd_rx: Receiver<SerialCommand>,
    controller: Arc<SerialController>,
    line_sender_opt: Option<Sender<LineProgress>>,
    status_sender_opt: Option<Sender<SerialStatusEvent>>,
) {
    let line_sender = Arc::new(Mutex::new(line_sender_opt));
    let status_sender = Arc::new(Mutex::new(status_sender_opt));

    let mut serial_port: Option<Box<dyn serialport::SerialPort>> = None;

    let (ack_tx, mut ack_rx) = tokio::sync::mpsc::channel::<SerialAck>(256);

    let mut stream_state = StreamState::Idle;
    let mut pending_lines: VecDeque<GCodeLine> = VecDeque::new();
    let mut in_flight: Vec<InFlightItem> = Vec::new();
    let mut window_size: usize = 1;
    let mut timeout_ms: u64 = 2000;
    let mut max_retries: usize = 3;

    let mut current_line_idx: usize = 0;
    let mut total_lines: usize = 0;
    let mut ok_count: u64 = 0;
    let mut error_count: u64 = 0;
    let mut retry_count: u64 = 0;
    let mut last_ack: Option<String> = None;
    let mut last_error: Option<String> = None;

    let mut read_thread_handle: Option<std::thread::JoinHandle<()>> = None;
    let mut read_stop_flag: Option<Arc<std::sync::atomic::AtomicBool>> = None;

    let mut status_timer = tokio::time::interval(Duration::from_millis(200));
    status_timer.tick().await;

    loop {
        tokio::select! {
            cmd = cmd_rx.recv() => {
                match cmd {
                    Some(SerialCommand::Open { port_name, baud_rate, data_bits, stop_bits, parity }) => {
                        if serial_port.is_some() {
                            if let Some(flag) = &read_stop_flag {
                                flag.store(true, Ordering::SeqCst);
                            }
                            if let Some(h) = read_thread_handle.take() {
                                let _ = h.join();
                            }
                            serial_port = None;
                            controller.is_connected.store(false, Ordering::SeqCst);
                        }

                        let parity_enum = match parity.as_str() {
                            "None" | "none" => Parity::None,
                            "Odd" | "odd" => Parity::Odd,
                            "Even" | "even" => Parity::Even,
                            _ => Parity::None,
                        };
                        let data_bits_enum = match data_bits {
                            5 => DataBits::Five,
                            6 => DataBits::Six,
                            7 => DataBits::Seven,
                            _ => DataBits::Eight,
                        };
                        let stop_bits_enum = match stop_bits {
                            2 => StopBits::Two,
                            _ => StopBits::One,
                        };

                        match serialport::new(&port_name, baud_rate)
                            .data_bits(data_bits_enum)
                            .parity(parity_enum)
                            .stop_bits(stop_bits_enum)
                            .flow_control(serialport::FlowControl::None)
                            .timeout(Duration::from_millis(50))
                            .open()
                        {
                            Ok(port) => {
                                let port_clone = port.try_clone().ok();
                                serial_port = Some(port);
                                controller.is_connected.store(true, Ordering::SeqCst);

                                if let Some(port_rx) = port_clone {
                                    let stop_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
                                    let stop_flag_clone = Arc::clone(&stop_flag);
                                    let ack_tx_clone = ack_tx.clone();

                                    let handle = std::thread::spawn(move || {
                                        read_serial_thread(port_rx, stop_flag_clone, ack_tx_clone);
                                    });

                                    read_stop_flag = Some(stop_flag);
                                    read_thread_handle = Some(handle);
                                }

                                emit_status(
                                    &status_sender,
                                    "connected",
                                    "connected",
                                    flow_state_name(&stream_state),
                                    &in_flight,
                                    window_size,
                                    current_line_idx,
                                    total_lines,
                                    last_ack.clone(),
                                    last_error.clone(),
                                    ok_count,
                                    error_count,
                                    retry_count,
                                    pending_lines.len(),
                                ).await;
                            }
                            Err(e) => {
                                last_error = Some(e.to_string());
                                emit_status(
                                    &status_sender,
                                    "error",
                                    "disconnected",
                                    flow_state_name(&stream_state),
                                    &in_flight,
                                    window_size,
                                    current_line_idx,
                                    total_lines,
                                    last_ack.clone(),
                                    last_error.clone(),
                                    ok_count,
                                    error_count,
                                    retry_count,
                                    pending_lines.len(),
                                ).await;
                            }
                        }
                    }
                    Some(SerialCommand::Close) => {
                        stream_state = StreamState::Idle;
                        pending_lines.clear();
                        in_flight.clear();
                        current_line_idx = 0;
                        total_lines = 0;
                        ok_count = 0;
                        error_count = 0;
                        retry_count = 0;
                        last_ack = None;
                        last_error = None;

                        if let Some(flag) = &read_stop_flag {
                            flag.store(true, Ordering::SeqCst);
                        }
                        if let Some(h) = read_thread_handle.take() {
                            let _ = h.join();
                        }
                        read_stop_flag = None;
                        serial_port = None;
                        controller.is_connected.store(false, Ordering::SeqCst);

                        emit_status(
                            &status_sender,
                            "disconnected",
                            "disconnected",
                            flow_state_name(&stream_state),
                            &in_flight,
                            window_size,
                            current_line_idx,
                            total_lines,
                            last_ack.clone(),
                            last_error.clone(),
                            ok_count,
                            error_count,
                            retry_count,
                            pending_lines.len(),
                        ).await;
                    }
                    Some(SerialCommand::StartStream { lines, start_line, window_size: ws, timeout_ms: tmo, max_retries: mr }) => {
                        pending_lines.clear();
                        in_flight.clear();
                        window_size = ws.max(1);
                        timeout_ms = tmo.max(100);
                        max_retries = mr;
                        total_lines = lines.len();
                        ok_count = 0;
                        error_count = 0;
                        retry_count = 0;
                        last_ack = None;
                        last_error = None;

                        let start_idx = start_line.min(lines.len().saturating_sub(1));
                        let mut first_valid_idx = None;
                        for (i, line) in lines.iter().enumerate().skip(start_idx) {
                            if !line.is_empty && !line.is_comment {
                                if first_valid_idx.is_none() {
                                    first_valid_idx = Some(i);
                                }
                                pending_lines.push_back(line.clone());
                            }
                        }
                        current_line_idx = first_valid_idx.unwrap_or(start_line);

                        stream_state = StreamState::Running;

                        fill_window(
                            &mut pending_lines,
                            &mut in_flight,
                            window_size,
                            max_retries,
                            &mut serial_port,
                            &mut current_line_idx,
                            &line_sender,
                        ).await;

                        emit_status(
                            &status_sender,
                            "stream_start",
                            if controller.is_connected.load(Ordering::SeqCst) { "connected" } else { "disconnected" },
                            flow_state_name(&stream_state),
                            &in_flight,
                            window_size,
                            current_line_idx.saturating_sub(1),
                            total_lines,
                            last_ack.clone(),
                            last_error.clone(),
                            ok_count,
                            error_count,
                            retry_count,
                            pending_lines.len(),
                        ).await;
                    }
                    Some(SerialCommand::Pause) => {
                        if matches!(stream_state, StreamState::Running) {
                            stream_state = StreamState::Paused;
                            emit_status(
                                &status_sender,
                                "paused",
                                if controller.is_connected.load(Ordering::SeqCst) { "connected" } else { "disconnected" },
                                flow_state_name(&stream_state),
                                &in_flight,
                                window_size,
                                current_line_idx.saturating_sub(1),
                                total_lines,
                                last_ack.clone(),
                                last_error.clone(),
                                ok_count,
                                error_count,
                                retry_count,
                                pending_lines.len(),
                            ).await;
                        }
                    }
                    Some(SerialCommand::Resume) => {
                        if matches!(stream_state, StreamState::Paused) {
                            stream_state = StreamState::Running;
                            fill_window(
                                &mut pending_lines,
                                &mut in_flight,
                                window_size,
                                max_retries,
                                &mut serial_port,
                                &mut current_line_idx,
                                &line_sender,
                            ).await;
                            emit_status(
                                &status_sender,
                                "resumed",
                                if controller.is_connected.load(Ordering::SeqCst) { "connected" } else { "disconnected" },
                                flow_state_name(&stream_state),
                                &in_flight,
                                window_size,
                                current_line_idx.saturating_sub(1),
                                total_lines,
                                last_ack.clone(),
                                last_error.clone(),
                                ok_count,
                                error_count,
                                retry_count,
                                pending_lines.len(),
                            ).await;
                        }
                    }
                    Some(SerialCommand::Stop) => {
                        stream_state = StreamState::Idle;
                        pending_lines.clear();
                        in_flight.clear();
                        emit_status(
                            &status_sender,
                            "stopped",
                            if controller.is_connected.load(Ordering::SeqCst) { "connected" } else { "disconnected" },
                            flow_state_name(&stream_state),
                            &in_flight,
                            window_size,
                            current_line_idx.saturating_sub(1),
                            total_lines,
                            last_ack.clone(),
                            last_error.clone(),
                            ok_count,
                            error_count,
                            retry_count,
                            pending_lines.len(),
                        ).await;
                    }
                    Some(SerialCommand::SendSingle { line }) => {
                        if let Some(ref mut port) = serial_port {
                            let data = format!("{}\n", line.trim());
                            let _ = port.write_all(data.as_bytes());
                            let _ = port.flush();
                        }
                    }
                    None => {
                        break;
                    }
                }
            }

            ack = ack_rx.recv() => {
                if let Some(ack_msg) = ack {
                    match ack_msg.ack_type {
                        AckType::Ok => {
                            ok_count += 1;
                            last_ack = Some(ack_msg.content.clone());

                            if !in_flight.is_empty() {
                                in_flight.remove(0);
                            }

                            if matches!(stream_state, StreamState::Running) {
                                fill_window(
                                    &mut pending_lines,
                                    &mut in_flight,
                                    window_size,
                                    max_retries,
                                    &mut serial_port,
                                    &mut current_line_idx,
                                    &line_sender,
                                ).await;

                                if pending_lines.is_empty() && in_flight.is_empty() {
                                    stream_state = StreamState::Idle;
                                    emit_status(
                                        &status_sender,
                                        "stream_complete",
                                        if controller.is_connected.load(Ordering::SeqCst) { "connected" } else { "disconnected" },
                                        flow_state_name(&stream_state),
                                        &in_flight,
                                        window_size,
                                        current_line_idx.saturating_sub(1),
                                        total_lines,
                                        last_ack.clone(),
                                        last_error.clone(),
                                        ok_count,
                                        error_count,
                                        retry_count,
                                        pending_lines.len(),
                                    ).await;
                                }
                            }
                        }
                        AckType::Error => {
                            error_count += 1;
                            last_error = Some(ack_msg.content.clone());

                            if !in_flight.is_empty() {
                                let item = &mut in_flight[0];
                                if item.retries < max_retries {
                                    item.retries += 1;
                                    retry_count += 1;
                                    item.sent_at = Instant::now();

                                    if let Some(ref mut port) = serial_port {
                                        let data = format!("{}\n", item.line.cleaned);
                                        let _ = port.write_all(data.as_bytes());
                                        let _ = port.flush();
                                    }
                                } else {
                                    in_flight.remove(0);
                                }
                            }

                            if matches!(stream_state, StreamState::Running) {
                                fill_window(
                                    &mut pending_lines,
                                    &mut in_flight,
                                    window_size,
                                    max_retries,
                                    &mut serial_port,
                                    &mut current_line_idx,
                                    &line_sender,
                                ).await;
                            }
                        }
                        AckType::Other => {
                            last_ack = Some(ack_msg.content.clone());
                        }
                    }
                }
            }

            _ = status_timer.tick() => {
                let now = Instant::now();
                let mut has_timeout = false;

                if !in_flight.is_empty() {
                    let elapsed = now.duration_since(in_flight[0].sent_at);
                    if elapsed.as_millis() as u64 >= timeout_ms {
                        let item = &mut in_flight[0];
                        if item.retries < max_retries {
                            item.retries += 1;
                            retry_count += 1;
                            item.sent_at = Instant::now();

                            if let Some(ref mut port) = serial_port {
                                let data = format!("{}\n", item.line.cleaned);
                                let _ = port.write_all(data.as_bytes());
                                let _ = port.flush();
                            }
                        } else {
                            error_count += 1;
                            last_error = Some(format!("指令超时且重试耗尽: {}", item.line.cleaned));
                            in_flight.remove(0);
                            has_timeout = true;
                        }
                    }
                }

                if has_timeout && matches!(stream_state, StreamState::Running) {
                    fill_window(
                        &mut pending_lines,
                        &mut in_flight,
                        window_size,
                        max_retries,
                        &mut serial_port,
                        &mut current_line_idx,
                        &line_sender,
                    ).await;
                }

                emit_status(
                    &status_sender,
                    "tick",
                    if controller.is_connected.load(Ordering::SeqCst) { "connected" } else { "disconnected" },
                    flow_state_name(&stream_state),
                    &in_flight,
                    window_size,
                    current_line_idx.saturating_sub(1),
                    total_lines,
                    last_ack.clone(),
                    last_error.clone(),
                    ok_count,
                    error_count,
                    retry_count,
                    pending_lines.len(),
                ).await;
            }
        }
    }

    if let Some(flag) = &read_stop_flag {
        flag.store(true, Ordering::SeqCst);
    }
    if let Some(h) = read_thread_handle.take() {
        let _ = h.join();
    }
}

fn read_serial_thread(
    mut port: Box<dyn serialport::SerialPort>,
    stop_flag: Arc<std::sync::atomic::AtomicBool>,
    ack_tx: tokio::sync::mpsc::Sender<SerialAck>,
) {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return,
    };

    let mut buffer = [0u8; READ_BUFFER_SIZE];
    let mut line_buf: Vec<u8> = Vec::with_capacity(256);

    loop {
        if stop_flag.load(Ordering::SeqCst) {
            break;
        }

        match port.read(&mut buffer) {
            Ok(n) if n > 0 => {
                for &byte in &buffer[..n] {
                    if byte == b'\n' || byte == b'\r' {
                        if !line_buf.is_empty() {
                            if let Ok(line) = std::str::from_utf8(&line_buf) {
                                let line_trim = line.trim().to_string();
                                let ack_type = parse_ack_type(&line_trim);
                                let ack = SerialAck {
                                    ack_type,
                                    content: line_trim,
                                };
                                let tx_clone = ack_tx.clone();
                                let _ = rt.block_on(async {
                                    let _ = tx_clone.send(ack).await;
                                });
                            }
                            line_buf.clear();
                        }
                    } else {
                        line_buf.push(byte);
                        if line_buf.len() > 1024 {
                            line_buf.clear();
                        }
                    }
                }
            }
            Ok(_) => {}
            Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

fn parse_ack_type(line: &str) -> AckType {
    let upper = line.to_uppercase();
    if upper.starts_with("OK") || upper == "OK" {
        AckType::Ok
    } else if upper.starts_with("ERROR")
        || upper.starts_with("ERR")
        || upper.starts_with("ALARM")
        || upper.starts_with("NACK")
    {
        AckType::Error
    } else {
        AckType::Other
    }
}

async fn fill_window(
    pending: &mut VecDeque<GCodeLine>,
    in_flight: &mut Vec<InFlightItem>,
    window_size: usize,
    _max_retries: usize,
    serial_port: &mut Option<Box<dyn serialport::SerialPort>>,
    current_idx: &mut usize,
    line_sender: &Arc<Mutex<Option<Sender<LineProgress>>>>,
) {
    while in_flight.len() < window_size && !pending.is_empty() {
        if let Some(line) = pending.pop_front() {
            *current_idx = line.index + 1;

            if let Some(ref mut port) = serial_port {
                let _ = port.write_all(format!("{}\n", line.cleaned).as_bytes());
                let _ = port.flush();
            }

            in_flight.push(InFlightItem {
                line: line.clone(),
                sent_at: Instant::now(),
                retries: 0,
            });

            if let Ok(sender_guard) = line_sender.lock() {
                if let Some(ref sender) = *sender_guard {
                    let _ = sender.try_send(LineProgress {
                        line_index: line.index,
                        line_content: line.raw,
                    });
                }
            }
        }
    }
}

async fn emit_status(
    status_sender: &Arc<Mutex<Option<Sender<SerialStatusEvent>>>>,
    event_type: &str,
    connection_state: &str,
    flow_state: &str,
    in_flight: &[InFlightItem],
    window_size: usize,
    current_line: usize,
    total_lines: usize,
    last_ack: Option<String>,
    last_error: Option<String>,
    ok_count: u64,
    error_count: u64,
    retry_count: u64,
    queue_remaining: usize,
) {
    if let Ok(sender_guard) = status_sender.lock() {
        if let Some(ref sender) = *sender_guard {
            let evt = SerialStatusEvent {
                event_type: event_type.to_string(),
                connection_state: connection_state.to_string(),
                flow_state: flow_state.to_string(),
                queue_size: queue_remaining + in_flight.len(),
                queue_capacity: QUEUE_CAPACITY,
                window_size,
                in_flight: in_flight.len(),
                current_line,
                total_lines,
                last_ack,
                last_error,
                ok_count,
                error_count,
                retry_count,
            };
            let _ = sender.try_send(evt);
        }
    }
}
