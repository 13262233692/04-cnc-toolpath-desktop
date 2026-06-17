use crate::gcode::GCodeLine;
use crate::state::AppState;
use crate::{LineProgress, SerialConfig};
use serde::{Deserialize, Serialize};
use serialport::{DataBits, Parity, StopBits};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::{command, State};
use tauri::async_runtime::JoinHandle as TauriJoinHandle;
use tokio::sync::mpsc::Sender;
use tokio::time::sleep;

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
pub fn open_serial_port(
    config: SerialConfig,
    state: State<AppState>,
) -> Result<(), String> {
    let parity = match config.parity.as_str() {
        "None" | "none" => Parity::None,
        "Odd" | "odd" => Parity::Odd,
        "Even" | "even" => Parity::Even,
        _ => Parity::None,
    };
    let data_bits = match config.data_bits {
        5 => DataBits::Five,
        6 => DataBits::Six,
        7 => DataBits::Seven,
        _ => DataBits::Eight,
    };
    let stop_bits = match config.stop_bits {
        2 => StopBits::Two,
        _ => StopBits::One,
    };

    let port = serialport::new(&config.port_name, config.baud_rate)
        .data_bits(data_bits)
        .parity(parity)
        .stop_bits(stop_bits)
        .flow_control(serialport::FlowControl::None)
        .timeout(Duration::from_millis(1000))
        .open()
        .map_err(|e| format!("打开串口 {} 失败: {}", config.port_name, e))?;

    let mut port_guard = state.serial_port.lock().unwrap();
    *port_guard = Some(port);
    Ok(())
}

#[command]
pub fn close_serial_port(state: State<AppState>) -> Result<(), String> {
    state.is_stopped.store(true, Ordering::SeqCst);
    {
        let mut task_guard = state.send_task.lock().unwrap();
        if let Some(task) = task_guard.take() {
            task.abort();
        }
    }

    let mut port_guard = state.serial_port.lock().unwrap();
    if port_guard.is_some() {
        *port_guard = None;
    }
    state.is_stopped.store(false, Ordering::SeqCst);
    state.is_paused.store(false, Ordering::SeqCst);
    Ok(())
}

#[command]
pub fn send_single_line(
    line: String,
    state: State<AppState>,
) -> Result<(), String> {
    let mut port_guard = state.serial_port.lock().unwrap();
    if port_guard.is_none() {
        return Err("串口未打开".to_string());
    }
    let port = port_guard.as_mut().unwrap();
    let data = format!("{}\n", line.trim());
    port.write_all(data.as_bytes())
        .map_err(|e| format!("发送数据失败: {}", e))?;
    Ok(())
}

#[command]
pub fn pause_sending(state: State<AppState>) -> Result<(), String> {
    state.is_paused.store(true, Ordering::SeqCst);
    Ok(())
}

#[command]
pub fn resume_sending(state: State<AppState>) -> Result<(), String> {
    state.is_paused.store(false, Ordering::SeqCst);
    Ok(())
}

#[command]
pub fn stop_sending(state: State<AppState>) -> Result<(), String> {
    state.is_stopped.store(true, Ordering::SeqCst);
    state.is_paused.store(false, Ordering::SeqCst);
    {
        let mut task_guard = state.send_task.lock().unwrap();
        if let Some(task) = task_guard.take() {
            task.abort();
        }
    }
    Ok(())
}

#[command]
pub async fn send_gcode_stream(
    lines: Vec<GCodeLine>,
    delay_ms: u64,
    start_line: usize,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let sender_opt = state.line_sender.lock().unwrap().clone();
    let sender: Sender<LineProgress> = sender_opt.ok_or("发送通道未初始化")?;

    let serial_port_arc = Arc::clone(&state.serial_port);
    let is_paused_arc = Arc::clone(&state.is_paused);
    let is_stopped_arc = Arc::clone(&state.is_stopped);

    {
        let port_guard = state.serial_port.lock().unwrap();
        if port_guard.is_none() {
            return Err("串口未打开".to_string());
        }
    }

    state.is_stopped.store(false, Ordering::SeqCst);
    state.is_paused.store(false, Ordering::SeqCst);

    let actual_delay = if delay_ms == 0 { 10 } else { delay_ms };

    let handle: TauriJoinHandle<()> = tauri::async_runtime::spawn(async move {
        for line in lines.iter() {
            if is_stopped_arc.load(Ordering::SeqCst) {
                break;
            }
            if line.index < start_line {
                continue;
            }
            if line.is_empty || line.is_comment {
                let _ = sender
                    .send(LineProgress {
                        line_index: line.index,
                        line_content: line.raw.clone(),
                    })
                    .await;
                continue;
            }

            loop {
                if is_stopped_arc.load(Ordering::SeqCst) {
                    break;
                }
                if !is_paused_arc.load(Ordering::SeqCst) {
                    break;
                }
                sleep(Duration::from_millis(50)).await;
            }
            if is_stopped_arc.load(Ordering::SeqCst) {
                break;
            }

            {
                if let Ok(mut port_guard) = serial_port_arc.lock() {
                    if let Some(ref mut port) = *port_guard {
                        let data = format!("{}\n", line.cleaned);
                        let _ = port.write_all(data.as_bytes());
                        let _ = port.flush();
                    }
                }
            }

            let _ = sender
                .send(LineProgress {
                    line_index: line.index,
                    line_content: line.raw.clone(),
                })
                .await;

            sleep(Duration::from_millis(actual_delay)).await;
        }
    });

    {
        let mut task_guard = state.send_task.lock().unwrap();
        if let Some(old) = task_guard.replace(handle) {
            old.abort();
        }
    }

    Ok(())
}
