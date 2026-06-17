use std::sync::{Arc, Mutex};
use tauri::async_runtime::JoinHandle as TauriJoinHandle;
use tokio::sync::mpsc::Sender;
use std::sync::atomic::AtomicBool;
use crate::LineProgress;

pub struct AppState {
    pub serial_port: Arc<Mutex<Option<Box<dyn serialport::SerialPort>>>>,
    pub line_sender: Mutex<Option<Sender<LineProgress>>>,
    pub send_task: Mutex<Option<TauriJoinHandle<()>>>,
    pub is_paused: Arc<AtomicBool>,
    pub is_stopped: Arc<AtomicBool>,
}
