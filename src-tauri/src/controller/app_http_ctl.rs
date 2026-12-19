use serde::{Deserialize, Serialize};

use crate::{config::{app_state::AppState, http_pool}, service::app_http_svc};

#[derive(Serialize, Deserialize)]
pub struct AppHttpGetProxyLocationParam {
    pub proxy_id: String,
}

#[tauri::command]
pub async fn app_http_get_proxy_location(body: AppHttpGetProxyLocationParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request(
        "app_http_get_proxy_location", request_scope, &state, app_http_svc::get_proxy_location(body, &state),
    ).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct AppHttpGetReverseProxyLocationParam {
    pub reverse_proxy_id: String,
}

#[tauri::command]
pub async fn app_http_get_reverse_proxy_location(body: AppHttpGetReverseProxyLocationParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request(
        "app_http_get_reverse_proxy_location", request_scope, &state, app_http_svc::get_reverse_proxy_location(body, &state),
    ).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}

#[derive(Serialize, Deserialize)]
pub struct AppHttpGetEmbyIconLibraryParam {
    pub url: String,
}

#[tauri::command]
pub async fn app_http_get_emby_icon_library(body: AppHttpGetEmbyIconLibraryParam, request_scope: Option<String>, state: tauri::State<'_, AppState>) -> Result<String, String> {
    let res = http_pool::run_page_request(
        "app_http_get_emby_icon_library", request_scope, &state, app_http_svc::get_emby_icon_library(body, &state),
    ).await;
    if res.is_err() {
        return Err(res.err().unwrap().to_string());
    }
    Ok(res.unwrap())
}
