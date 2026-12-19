//! Tauri shell: commands and wiring.

mod commands;
mod error;
mod finder;
mod past;
mod room;
mod service;
#[cfg(test)]
mod testing;

use std::fs;

use racetime_async_store::Store;
use racetime_client::Client;
use service::Service;
use tauri::{Builder, Manager, Runtime};

fn configure<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::app_info,
        commands::resume_requests,
        commands::list_categories,
        commands::star_category,
        commands::race_from_link,
        commands::list_goals,
        commands::search_racers,
        commands::find_races,
        commands::open_race,
        commands::active_race,
        commands::race_state,
        commands::start_race,
        commands::cancel_race,
        commands::finish_race,
        commands::forfeit_race,
        commands::pause_race,
        commands::resume_race,
        commands::enter_time,
        commands::undo_end,
        commands::history,
        commands::statistics,
        commands::save_notes,
        commands::delete_result,
    ])
}

/// Start the desktop application and block until it exits.
pub fn run() {
    configure(tauri::Builder::default())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            fs::create_dir_all(&dir)?;
            let store = Store::open(&dir.join("racetime-async.sqlite"))?;
            let clock = || chrono::Utc::now().timestamp_millis();
            app.manage(Service::new(client(), store, clock));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start the application");
}

/// Development builds can be pointed at a local stand-in for racetime.gg.
fn client() -> Client {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("RACETIME_ASYNC_URL") {
        return Client::with_transport(racetime_client::HttpTransport::new(&url));
    }
    Client::new()
}
