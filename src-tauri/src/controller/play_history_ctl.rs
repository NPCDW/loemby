use serde::{Deserialize, Serialize};

use crate::config::app_state::AppState;
use crate::mapper::play_history_mapper;
use crate::mapper::play_history_mapper::PlayHistory;

#[derive(Serialize, Deserialize)]
pub struct PagePlayHistoryParam {
    pub page_number: i32,
    pub page_size: i32,
    pub emby_server_id: Option<String>,
    pub series_name: Option<String>,
    pub item_name: Option<String>,
}

#[tauri::command]
pub async fn page_play_history(body: PagePlayHistoryParam, state: tauri::State<'_, AppState>) -> Result<(u32, Vec<PlayHistory>), String> {
    let res = play_history_mapper::page(body, &state.db_pool).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[tauri::command]
pub async fn update_play_history(body: PlayHistory, state: tauri::State<'_, AppState>) -> Result<u64, String> {
    let res = play_history_mapper::update_by_id(body, &state.db_pool).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap().rows_affected())
}
