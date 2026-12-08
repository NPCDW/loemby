use serde::{Deserialize, Serialize};
use crate::config::app_state::AppState;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RuntimeConfig {
    pub version: String,
    pub app_config: super::app_config::Config,
    pub axum_port: u16,
}

pub async fn get_runtime_config(state: tauri::State<'_, AppState>) -> Result<RuntimeConfig, ()> {
    let version = env!("CARGO_PKG_VERSION").to_string();
    let app_config = state.app_config.clone();
    let mut axum_port = 0;
    for _ in 0..200 {
        if let Some(axum_state) = state.auxm_app_state.read().await.as_ref() {
            axum_port = axum_state.port;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    Ok(RuntimeConfig {
        version,
        app_config,
        axum_port,
    })
}