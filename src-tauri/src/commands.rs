use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{
    error::Result,
    finder::{Category, RaceQuery, RaceResults, Racer},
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
