mod gcode;
mod serial;
mod state;

use serde::{Deserialize, Serialize};
use state::AppState;
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use tauri::Manager;
use tokio::sync::mpsc;

#[derive(Clone, Serialize, Deserialize)]
pub struct LineProgress {
    pub line_index: usize,
    pub line_content: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SerialConfig {
    pub port_name: String,
    pub baud_rate: u32,
    pub data_bits: u8,
    pub stop_bits: u8,
    pub parity: String,
}

fn main() {
    env_logger::init();
    let (tx, rx) = mpsc::channel::<LineProgress>(1000);
    let state = AppState {
        serial_port: Arc::new(Mutex::new(None)),
        line_sender: Mutex::new(Some(tx)),
        send_task: Mutex::new(None),
        is_paused: Arc::new(AtomicBool::new(false)),
        is_stopped: Arc::new(AtomicBool::new(false)),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            gcode::parse_gcode_file,
            serial::list_serial_ports,
            serial::open_serial_port,
            serial::close_serial_port,
            serial::send_gcode_stream,
            serial::pause_sending,
            serial::resume_sending,
            serial::stop_sending,
            serial::send_single_line,
        ])
        .setup(|app| {
            let app_handle = app.handle();
            tauri::async_runtime::spawn(async move {
                let mut rx = rx;
                while let Some(progress) = rx.recv().await {
                    let _ = app_handle.emit_all("line-progress", &progress);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
