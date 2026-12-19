use std::{collections::HashMap, sync::Arc};

use reqwest_middleware::ClientWithMiddleware;
use serde::{Deserialize, Serialize};
use tauri::async_runtime::RwLock;
use tokio_util::sync::CancellationToken;

use crate::{config::{self, db_pool::DbPool}, service::axum_svc::AxumAppState};

pub struct AppState {
    pub app_handle: tauri::AppHandle,
    pub app_config: config::app_config::Config,
    pub auxm_app_state: Arc::<RwLock<Option<AxumAppState>>>,
    pub api_reqwest_pool: Arc::<RwLock<HashMap<String, ClientWithMiddleware>>>,
    pub image_reqwest_pool: Arc::<RwLock<HashMap<String, ClientWithMiddleware>>>,
    pub stream_reqwest_pool: Arc::<RwLock<HashMap<String, ClientWithMiddleware>>>,
    pub page_request_cancellations: Arc::<RwLock<HashMap<String, CancellationToken>>>,
    pub db_pool: DbPool,
    pub emby_server_cache: Arc::<RwLock<HashMap<String, crate::mapper::emby_server_mapper::EmbyServer>>>,
    pub global_config_cache: Arc::<RwLock<HashMap<String, String>>>,
    pub proxy_server_cache: Arc::<RwLock<HashMap<String, String>>>,
    pub reverse_proxy_server_cache: Arc::<RwLock<HashMap<String, String>>>,
    pub emby_http_cache: Arc::<RwLock<HashMap<String, String>>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TauriNotify {
    pub event_type: String,
    pub message_type: String,
    pub title: Option<String>,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StartupErrorKind {
    ConfigFormat,
    DbConnect,
    DbMigration,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StartupError {
    pub kind: StartupErrorKind,
    pub version: String,
    pub title: String,
    pub message: String,
    pub detail: String,
    pub config_path: Option<String>,
    pub db_type: Option<String>,
    pub db_target: Option<String>,
}

#[derive(Default)]
pub struct StartupState {
    pub error: RwLock<Option<StartupError>>,
    pub init_lock: tauri::async_runtime::Mutex<()>,
}
