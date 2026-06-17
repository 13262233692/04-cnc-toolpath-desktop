mod gcode;
mod serial;
mod state;
mod kinematics;

use serde::{Deserialize, Serialize};
use state::{AppState, SerialController, SerialStatusEvent};
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
use tauri::Manager;
use tokio::sync::mpsc;
use kinematics::MachineConfig;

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

    let (line_tx, line_rx) = mpsc::channel::<LineProgress>(2000);
    let (status_tx, status_rx) = mpsc::channel::<SerialStatusEvent>(512);

    let controller = Arc::new(SerialController {
        worker_handle: Mutex::new(None),
        cmd_tx: Mutex::new(None),
        is_connected: Arc::new(AtomicBool::new(false)),
    });

    let state = AppState {
        serial: Arc::clone(&controller),
        line_sender: Mutex::new(Some(line_tx)),
        status_sender: Mutex::new(Some(status_tx)),
        machine_config: Mutex::new(MachineConfig::default()),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            gcode::parse_gcode_file,
            gcode::get_machine_config,
            gcode::set_machine_config,
            gcode::convert_3axis_to_5axis,
            gcode::export_five_axis_gcode,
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

            let app_handle_clone = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                let mut rx = line_rx;
                while let Some(progress) = rx.recv().await {
                    let _ = app_handle_clone.emit_all("line-progress", &progress);
                }
            });

            let app_handle_clone2 = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                let mut rx = status_rx;
                while let Some(status) = rx.recv().await {
                    let _ = app_handle_clone2.emit_all("serial-status", &status);
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
