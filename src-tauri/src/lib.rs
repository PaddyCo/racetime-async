//! Tauri shell: commands and wiring.

mod commands;

use tauri::{Builder, Runtime};

fn configure<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![commands::app_info])
}

/// Start the desktop application and block until it exits.
pub fn run() {
    configure(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("failed to start the application");
}
