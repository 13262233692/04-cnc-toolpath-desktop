use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use tokio::sync::mpsc::Sender;
use tauri::async_runtime::JoinHandle as TauriJoinHandle;
use crate::LineProgress;
use crate::kinematics::MachineConfig;

pub struct AppState {
    pub serial: Arc<SerialController>,
    pub line_sender: Mutex<Option<Sender<LineProgress>>>,
    pub status_sender: Mutex<Option<Sender<SerialStatusEvent>>>,
    pub machine_config: Mutex<MachineConfig>,
}

pub struct SerialController {
    pub worker_handle: Mutex<Option<TauriJoinHandle<()>>>,
    pub cmd_tx: Mutex<Option<Sender<SerialCommand>>>,
    pub is_connected: Arc<AtomicBool>,
}

#[derive(Debug)]
pub enum SerialCommand {
    Open {
        port_name: String,
        baud_rate: u32,
        data_bits: u8,
        stop_bits: u8,
        parity: String,
    },
    Close,
    StartStream {
        lines: Vec<crate::gcode::GCodeLine>,
        start_line: usize,
        window_size: usize,
        timeout_ms: u64,
        max_retries: usize,
    },
    Pause,
    Resume,
    Stop,
    SendSingle {
        line: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SerialStatusEvent {
    pub event_type: String,
    pub connection_state: String,
    pub flow_state: String,
    pub queue_size: usize,
    pub queue_capacity: usize,
    pub window_size: usize,
    pub in_flight: usize,
    pub current_line: usize,
    pub total_lines: usize,
    pub last_ack: Option<String>,
    pub last_error: Option<String>,
    pub ok_count: u64,
    pub error_count: u64,
    pub retry_count: u64,
}
