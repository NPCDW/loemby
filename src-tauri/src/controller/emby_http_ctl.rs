use serde::{Deserialize, Serialize};

use crate::{config::{app_state::AppState, http_pool}, service::media_http_svc};


#[derive(Serialize, Deserialize)]
pub struct EmbyGetServerInfoParam {
    pub emby_server_id: String,
}

#[tauri::command]
pub async fn emby_get_server_info(body: EmbyGetServerInfoParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_get_server_info", request_scope, &state, media_http_svc::get_server_info(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyAuthenticateByNameParam {
    pub emby_server_id: String,
}

#[tauri::command]
pub async fn emby_authenticate_by_name(body: EmbyAuthenticateByNameParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_authenticate_by_name", request_scope, &state, media_http_svc::authenticate_by_name(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyLogoutParam {
    pub emby_server_id: String,
}

#[tauri::command]
pub async fn emby_logout(body: EmbyLogoutParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_logout", request_scope, &state, media_http_svc::logout(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbySearchParam {
    pub emby_server_id: String,
    pub search_str: String,
    pub item_types: Vec<String>,
    pub start_index: u32,
    pub limit: u32,
}

#[tauri::command]
pub async fn emby_search(body: EmbySearchParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_search", request_scope, &state, media_http_svc::search(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetContinuePlayListParam {
    pub emby_server_id: String,
    pub start_index: u32,
    pub limit: u32,
}

#[tauri::command]
pub async fn emby_get_continue_play_list(body: EmbyGetContinuePlayListParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_get_continue_play_list", request_scope, &state, media_http_svc::get_continue_play_list(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetFavoriteListParam {
    pub emby_server_id: String,
    pub start_index: u32,
    pub limit: u32,
}

#[tauri::command]
pub async fn emby_get_favorite_list(body: EmbyGetFavoriteListParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_get_favorite_list", request_scope, &state, media_http_svc::get_favorite_list(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetMediaLibraryListParam {
    pub emby_server_id: String,
}

#[tauri::command]
pub async fn emby_get_media_library_list(body: EmbyGetMediaLibraryListParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_get_media_library_list", request_scope, &state, media_http_svc::get_media_library_list(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetMediaLibraryChildLatestParam {
    pub emby_server_id: String,
    pub parent_id: String,
    pub limit: u32,
}

#[tauri::command]
pub async fn emby_get_media_library_child_latest(body: EmbyGetMediaLibraryChildLatestParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_get_media_library_child_latest", request_scope, &state, media_http_svc::get_media_library_child_latest(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyGetMediaLibraryChildParam {
    pub emby_server_id: String,
    pub parent_id: String,
    pub start_index: u32,
    pub limit: u32,
}

#[tauri::command]
pub async fn emby_get_media_library_child(body: EmbyGetMediaLibraryChildParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_get_media_library_child", request_scope, &state, media_http_svc::get_media_library_child(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyCountParam {
    pub emby_server_id: String,
}

#[tauri::command]
pub async fn emby_count(body: EmbyCountParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_count", request_scope, &state, media_http_svc::count(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyItemsParam {
    pub emby_server_id: String,
    pub item_id: String,
}

#[tauri::command]
pub async fn emby_items(body: EmbyItemsParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_items", request_scope, &state, media_http_svc::items(body, &state, false)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbySeasonsParam {
    pub emby_server_id: String,
    pub series_id: String,
}

#[tauri::command]
pub async fn emby_seasons(body: EmbySeasonsParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_seasons", request_scope, &state, media_http_svc::seasons(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyEpisodesParam {
    pub emby_server_id: String,
    pub series_id: String,
    pub season_id: String,
    pub start_item_id: Option<String>,
    pub start_index: Option<u32>,
    pub limit: Option<u32>,
    pub extend_fields: Option<bool>,
}

#[tauri::command]
pub async fn emby_episodes(body: EmbyEpisodesParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_episodes", request_scope, &state, media_http_svc::episodes(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyStarParam {
    pub emby_server_id: String,
    pub item_id: String,
}

#[tauri::command]
pub async fn emby_star(body: EmbyStarParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_star", request_scope, &state, media_http_svc::star(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyUnstarParam {
    pub emby_server_id: String,
    pub item_id: String,
}

#[tauri::command]
pub async fn emby_unstar(body: EmbyUnstarParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_unstar", request_scope, &state, media_http_svc::unstar(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyPlayedParam {
    pub emby_server_id: String,
    pub item_id: String,
}

#[tauri::command]
pub async fn emby_played(body: EmbyPlayedParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_played", request_scope, &state, media_http_svc::played(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyUnplayedParam {
    pub emby_server_id: String,
    pub item_id: String,
}

#[tauri::command]
pub async fn emby_unplayed(body: EmbyUnplayedParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_unplayed", request_scope, &state, media_http_svc::unplayed(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct EmbyHideFromResumeParam {
    pub emby_server_id: String,
    pub item_id: String,
    pub hide: bool,
}

#[tauri::command]
pub async fn emby_hide_from_resume(body: EmbyHideFromResumeParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request("emby_hide_from_resume", request_scope, &state, media_http_svc::hide_from_resume(body, &state)).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}
