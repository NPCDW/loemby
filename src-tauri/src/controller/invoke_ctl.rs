use serde::{Deserialize, Serialize};
use crate::config::app_state::{AppState, StartupError, StartupState};
use crate::config::runtime_config;
use crate::service::{cache_svc, player_svc, simkl_http_svc, trakt_http_svc, updater_svc};
use tauri::Manager;

#[tauri::command]
pub async fn get_startup_error(state: tauri::State<'_, StartupState>) -> Result<Option<StartupError>, String> {
    Ok(state.error.read().await.clone())
}

#[tauri::command]
pub async fn retry_startup(app_handle: tauri::AppHandle, state: tauri::State<'_, StartupState>) -> Result<Option<StartupError>, String> {
    let _guard = state.init_lock.lock().await;
    if state.error.read().await.is_none() && app_handle.try_state::<AppState>().is_some() {
        return Ok(None);
    }
    let err = crate::try_init_app(&app_handle).await;
    *state.error.write().await = err.clone();
    Ok(err)
}

#[tauri::command]
pub async fn get_sys_info() -> Result<String, String> {
    let hostname = hostname::get();
    if hostname.is_err() {
        return Err(hostname.unwrap_err().to_string());
    }
    Ok(hostname.unwrap().to_string_lossy().into_owned())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PlayVideoParam {
    pub emby_server_id: String,
    pub series_id: Option<String>,
    pub item_id: String,
    pub playback_position_ticks: u64,
    pub use_direct_link: bool,
    pub select_policy: String,
    pub video_select: i32,
    pub audio_select: i32,
    pub subtitle_select: i32,
    pub version_select: usize,
    pub download: Option<bool>,
}

#[tauri::command]
pub async fn call_player(body: PlayVideoParam, state: tauri::State<'_, AppState>, app_handle: tauri::AppHandle) -> Result<(), String> {
    player_svc::call_player(body, &state, app_handle).await
}

#[tauri::command]
pub async fn go_trakt_auth(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let res = trakt_http_svc::go_trakt_auth(&state).await;
    if let Err(err) = res {
        return Err(format!("{}", err.to_string()));
    }
    Ok(())
}

#[tauri::command]
pub async fn go_simkl_auth(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let res = simkl_http_svc::go_simkl_auth(&state).await;
    if let Err(err) = res {
        return Err(format!("{}", err.to_string()));
    }
    Ok(())
}

#[tauri::command]
pub async fn open_url(url: String) -> Result<(), String> {
    let res = open::that(&url);
    if let Err(err) = res {
        return Err(format!("打开浏览器失败: {} ", err.to_string()));
    }
    Ok(())
}

#[tauri::command]
pub async fn check_update(app_handle: tauri::AppHandle) -> Result<Option<updater_svc::UpdateInfo>, String> {
    updater_svc::check(app_handle).await
}

#[tauri::command]
pub async fn install_update(app_handle: tauri::AppHandle, version: String) -> Result<(), String> {
    updater_svc::install(app_handle, version).await
}

#[tauri::command]
pub async fn restart_app(app_handle: tauri::AppHandle) {
    #[cfg(target_os = "linux")]
    {
        crate::request_linux_exec_restart(&app_handle);
    }
    #[cfg(not(target_os = "linux"))]
    {
        app_handle.restart()
    }
}

#[tauri::command]
pub async fn get_runtime_config(state: tauri::State<'_, AppState>) -> Result<runtime_config::RuntimeConfig, ()> {
    runtime_config::get_runtime_config(state).await
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CleanEmbyCacheParam {
    pub emby_server_id: Option<String>,
}

#[tauri::command]
pub async fn clean_emby_image_cache(body: CleanEmbyCacheParam, app_handle: tauri::AppHandle) -> Result<(), String> {
    let res = cache_svc::clean_emby_image(body.emby_server_id, true, &app_handle).await;
    if let Err(err) = res {
        return Err(format!("清理失败: {} ", err.to_string()));
    }
    Ok(())
}

#[tauri::command]
pub async fn clean_icon_cache(app_handle: tauri::AppHandle) -> Result<(), String> {
    let res = cache_svc::clean_icon(true, &app_handle).await;
    if let Err(err) = res {
        return Err(format!("清理失败: {} ", err.to_string()));
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OpenFolderParam {
    pub path_type: String,
}

#[tauri::command]
pub async fn open_folder(app_handle: tauri::AppHandle, body: OpenFolderParam) -> Result<(), String> {
    let path = match body.path_type.as_str() {
        "cache" => app_handle.path().resolve("cache", tauri::path::BaseDirectory::AppLocalData),
        "log" => app_handle.path().resolve("logs", tauri::path::BaseDirectory::AppLocalData),
        "inner_mpv" => app_handle.path().resolve("resources/mpv", tauri::path::BaseDirectory::Resource),
        "config" => app_handle.path().resolve("config", tauri::path::BaseDirectory::AppConfig),
        "db" => app_handle.path().resolve("db", tauri::path::BaseDirectory::AppConfig),
        _ => return Err(format!("未知的路径类型: {} ", body.path_type)),
    };
    if let Err(err) = path {
        return Err(format!("获取目录失败: {}", err.to_string()));
    }
    let mut target_path = path.unwrap();
    if !target_path.exists() {
        if let Some(parent) = target_path.parent() {
            if parent.exists() {
                target_path = parent.to_path_buf();
            }
        }
    }
    let res = open::that(target_path);
    if let Err(err) = res {
        return Err(format!("打开目录失败: {}", err.to_string()));
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OpenFileParam {
    pub path_type: String,
}

#[tauri::command]
pub async fn open_file(app_handle: tauri::AppHandle, body: OpenFileParam) -> Result<(), String> {
    let path = match body.path_type.as_str() {
        "keymap" => app_handle.path().resolve("resources/mpv/keymap/keymap.png", tauri::path::BaseDirectory::Resource,),
        _ => return Err(format!("未知的文件类型: {} ", body.path_type)),
    };
    if let Err(err) = path {
        return Err(format!("获取文件失败: {}", err.to_string()));
    }
    let res = open::that(path.unwrap());
    if let Err(err) = res {
        return Err(format!("打开文件失败: {}", err.to_string()));
    }
    Ok(())
}
