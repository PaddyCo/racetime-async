use racetime_async_core::Outcome;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{
    error::Result,
    finder::{self, Category, RaceQuery, RaceResults, Racer},
    past::{HistoryEntry, Statistics},
    room::{RaceState, RoomView},
    service::Service,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppInfo {
    pub version: String,
    /// How the app identifies itself to racetime.gg.
    pub user_agent: String,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        user_agent: racetime_client::USER_AGENT.to_owned(),
    }
}

/// Send requests again after racetime.gg blocked us. Only on the user's wish.
#[tauri::command]
pub fn resume_requests(service: State<'_, Service>) {
    service.client.resume();
}

#[tauri::command]
pub async fn list_categories(service: State<'_, Service>) -> Result<Vec<Category>> {
    service.categories().await
}

#[tauri::command]
pub fn star_category(service: State<'_, Service>, slug: String, starred: bool) -> Result<()> {
    service.star_category(&slug, starred)
}

#[tauri::command]
pub fn race_from_link(link: String) -> Result<String> {
    finder::race_from_link(&link)
}

#[tauri::command]
pub async fn list_goals(service: State<'_, Service>, category: String) -> Result<Vec<String>> {
    service.goals(category).await
}

#[tauri::command]
pub async fn search_racers(service: State<'_, Service>, term: String) -> Result<Vec<Racer>> {
    service.search_racers(&term).await
}

#[tauri::command]
pub async fn find_races(service: State<'_, Service>, query: RaceQuery) -> Result<RaceResults> {
    service.find_races(&query).await
}

#[tauri::command]
pub async fn open_race(service: State<'_, Service>, name: String) -> Result<RoomView> {
    service.open_race(&name).await
}

#[tauri::command]
pub fn active_race(service: State<'_, Service>) -> Result<Option<String>> {
    service.active_race()
}

#[tauri::command]
pub fn race_state(service: State<'_, Service>, name: String) -> Result<Option<RaceState>> {
    service.race_state(&name)
}

#[tauri::command]
pub fn start_race(service: State<'_, Service>, name: String) -> Result<RaceState> {
    service.start_race(&name)
}

#[tauri::command]
pub fn cancel_race(service: State<'_, Service>, name: String) -> Result<()> {
    service.cancel_race(&name)
}

#[tauri::command]
pub fn finish_race(service: State<'_, Service>, name: String) -> Result<RaceState> {
    service.end_race(&name, Outcome::Finished)
}

#[tauri::command]
pub fn forfeit_race(service: State<'_, Service>, name: String) -> Result<RaceState> {
    service.end_race(&name, Outcome::Forfeited)
}

#[tauri::command]
pub fn pause_race(service: State<'_, Service>, name: String) -> Result<RaceState> {
    service.pause_race(&name)
}

#[tauri::command]
pub fn resume_race(service: State<'_, Service>, name: String) -> Result<RaceState> {
    service.resume_race(&name)
}

#[tauri::command]
pub fn enter_time(service: State<'_, Service>, name: String, ms: i64) -> Result<RaceState> {
    service.enter_time(&name, ms)
}

#[tauri::command]
pub fn undo_end(service: State<'_, Service>, name: String) -> Result<Option<RaceState>> {
    service.undo_end(&name)
}

#[tauri::command]
pub async fn history(service: State<'_, Service>) -> Result<Vec<HistoryEntry>> {
    service.history()
}

#[tauri::command]
pub async fn statistics(service: State<'_, Service>) -> Result<Statistics> {
    service.statistics()
}

#[tauri::command]
pub fn save_notes(service: State<'_, Service>, name: String, notes: String) -> Result<()> {
    service.save_notes(&name, &notes)
}

#[tauri::command]
pub fn delete_result(service: State<'_, Service>, name: String) -> Result<()> {
    service.delete_result(&name)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tauri::{
        WebviewWindowBuilder,
        ipc::{CallbackFn, InvokeBody},
        test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets},
        webview::InvokeRequest,
    };

    #[test]
    fn app_info_is_served_over_ipc() {
        let app = crate::configure(mock_builder())
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();

        let response = get_ipc_response(
            &window,
            InvokeRequest {
                cmd: "app_info".into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: InvokeBody::default(),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .unwrap()
        .deserialize::<serde_json::Value>()
        .unwrap();

        assert_eq!(
            response,
            json!({
                "version": env!("CARGO_PKG_VERSION"),
                "userAgent": racetime_client::USER_AGENT,
            })
        );
    }
}
