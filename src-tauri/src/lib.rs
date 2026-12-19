//! Tauri shell: commands and wiring.

mod commands;
mod error;
mod finder;
mod past;
mod room;
mod service;
#[cfg(test)]
mod testing;
mod twitch;

use std::{error::Error, fs, path::PathBuf};

use commands::StartupError;
use racetime_async_store::Store;
use racetime_client::Client;
use service::Service;
use tauri::{AppHandle, Builder, Manager, Runtime};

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
        commands::race_chat,
        commands::export_database,
        commands::twitch_status,
        commands::connect_twitch,
        commands::poll_twitch_login,
        commands::disconnect_twitch,
        commands::race_vods,
    ])
}

/// Start the desktop application and block until it exits.
pub fn run() {
    configure(tauri::Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // The window explains what went wrong, see `StartupError`.
            match open_data(app.handle()) {
                Ok((store, twitch)) => {
                    let clock = || chrono::Utc::now().timestamp_millis();
                    app.manage(Service::new(client(), twitch, store, clock));
                }
                Err(error) => {
                    app.manage(StartupError(error.to_string()));
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start the application");
}

fn open_data<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<(Store, twitch_client::Client), Box<dyn Error>> {
    let dir = app.path().app_data_dir()?;
    fs::create_dir_all(&dir)?;
    let store = Store::open(&dir.join("racetime-async.sqlite"))?;
    Ok((store, twitch(dir.join("twitch.json"))))
}

/// Development builds can be pointed at a local stand-in for racetime.gg.
fn client() -> Client {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("RACETIME_ASYNC_URL") {
        return Client::with_transport(racetime_client::HttpTransport::new(&url));
    }
    Client::new()
}

/// Like [`client`]. A development build can also try out another client ID.
fn twitch(token_file: PathBuf) -> twitch_client::Client {
    use twitch_client::{CLIENT_ID, Client, HttpTransport};
    #[cfg(debug_assertions)]
    if let Ok(id) = std::env::var("RACETIME_ASYNC_TWITCH_CLIENT_ID") {
        let transport = match std::env::var("RACETIME_ASYNC_TWITCH_URL") {
            Ok(url) => HttpTransport::with_urls(&format!("{url}/oauth2"), &format!("{url}/helix")),
            Err(_) => HttpTransport::new(),
        };
        return Client::new(transport, &id, token_file);
    }
    Client::new(HttpTransport::new(), CLIENT_ID, token_file)
}
