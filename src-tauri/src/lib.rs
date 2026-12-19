#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::{collections::HashMap, sync::Arc};

use service::axum_svc;
use tauri::{async_runtime::RwLock, Manager};

mod controller;
mod config;
mod mapper;
mod service;
mod util;

use controller::app_http_ctl::{app_http_get_emby_icon_library, app_http_get_proxy_location, app_http_get_reverse_proxy_location};
use controller::emby_http_ctl::{emby_get_server_info, emby_authenticate_by_name, emby_logout, emby_search, emby_get_continue_play_list, emby_get_favorite_list, emby_get_media_library_list, emby_get_media_library_child_latest, emby_get_media_library_child, emby_count, emby_items, emby_seasons, emby_episodes, emby_star, emby_unstar, emby_played, emby_unplayed, emby_hide_from_resume};
use controller::proxy_server_ctl::{get_proxy_server, list_all_proxy_server, add_proxy_server, update_proxy_server, delete_proxy_server};
use controller::reverse_proxy_server_ctl::{list_all_reverse_proxy_server, add_reverse_proxy_server, update_reverse_proxy_server, delete_reverse_proxy_server};
use controller::play_history_ctl::{page_play_history, update_play_history};
use controller::global_config_ctl::{get_global_config, list_all_global_config, add_global_config, update_global_config, delete_global_config};
use controller::emby_server_ctl::{get_emby_server, list_all_emby_server, add_emby_server, update_emby_server, defer_emby_server_order, update_emby_server_order, delete_emby_server};
use controller::emby_line_ctl::{get_emby_line, list_all_emby_line, add_emby_line, update_emby_line, update_line_emby_server_name, delete_line_by_emby_server_id, delete_emby_line};
use controller::emby_icon_library_ctl::{list_all_emby_icon_library, add_emby_icon_library, update_emby_icon_library, delete_emby_icon_library};
use controller::invoke_ctl::{begin_page_request_scope, cancel_page_request_scope, get_startup_error, retry_startup, get_sys_info, call_player, go_trakt_auth, go_simkl_auth, open_url, check_update, install_update, restart_app, get_runtime_config, clean_emby_image_cache, clean_icon_cache, open_folder};
use config::app_state::{AppState, StartupError, StartupErrorKind, StartupState};

use crate::service::{cache_svc, updater_svc};

#[cfg(target_os = "linux")]
static LINUX_EXEC_RESTART: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
pub(crate) fn request_linux_exec_restart(app_handle: &tauri::AppHandle) {
    LINUX_EXEC_RESTART.store(true, Ordering::SeqCst);
    app_handle.exit(0);
}

pub(crate) async fn try_init_app(app_handle: &tauri::AppHandle) -> Option<StartupError> {
    let config_path = config::app_config::resolve_config_path(app_handle)
        .map(|p| p.to_string_lossy().to_string());
    let config_res = config::app_config::get_config(app_handle);
    let log_level = config_res
        .as_ref()
        .map(|c| c.log_level.as_str())
        .unwrap_or("info");
    config::log::init(app_handle, log_level);

    let config = match config_res {
        Ok(config) => config,
        Err(startup_err) => {
            tracing::error!("Read Config error: {:?}", startup_err);
            return Some(startup_err);
        }
    };
    tracing::info!("Read Config: {:?}", &config);

    if app_handle.try_state::<AppState>().is_none() {
        let db_pool = match config::db::init(app_handle, &config, config_path.clone()).await {
            Ok(pool) => pool,
            Err(startup_err) => {
                tracing::error!("Database init error: {:?}", startup_err);
                return Some(startup_err);
            }
        };

        let axum_app_state = Arc::new(RwLock::new(None));
        let axum_app_state_clone = axum_app_state.clone();
        let axum_handle = app_handle.clone();
        tauri::async_runtime::spawn(async move {
            let res = axum_svc::init_axum_svc(axum_app_state_clone, axum_handle).await;
            if res.is_err() {
                tracing::error!("{:#?}", res);
            }
        });

        app_handle.manage(AppState {
            app_handle: app_handle.clone(),
            app_config: config.clone(),
            auxm_app_state: axum_app_state,
            api_reqwest_pool: Arc::new(RwLock::new(HashMap::new())),
            image_reqwest_pool: Arc::new(RwLock::new(HashMap::new())),
            stream_reqwest_pool: Arc::new(RwLock::new(HashMap::new())),
            page_request_cancellations: Arc::new(RwLock::new(HashMap::new())),
            emby_server_cache: Arc::new(RwLock::new(HashMap::new())),
            global_config_cache: Arc::new(RwLock::new(HashMap::new())),
            proxy_server_cache: Arc::new(RwLock::new(HashMap::new())),
            reverse_proxy_server_cache: Arc::new(RwLock::new(HashMap::new())),
            emby_http_cache: Arc::new(RwLock::new(HashMap::new())),
            db_pool,
        });
    }

    let load_cache_res: anyhow::Result<()> = async {
        mapper::global_config_mapper::load_cache(&app_handle.state()).await?;
        mapper::proxy_server_mapper::load_cache(&app_handle.state()).await?;
        // 反代服务器缓存需在 emby_server 缓存之前加载，因为 emby_server 的 base_url 需要拼接反代地址
        mapper::reverse_proxy_server_mapper::load_cache(&app_handle.state()).await?;
        mapper::emby_server_mapper::load_cache(&app_handle.state()).await?;
        Ok(())
    }
    .await;

    if let Err(err) = load_cache_res {
        tracing::error!("加载数据库缓存失败: {:#?}", err);
        let db_target = if config.database_type == "postgres" {
            Some(config::db::mask_database_url(&config.database_url))
        } else {
            app_handle
                .path()
                .resolve("db/loemby.db", tauri::path::BaseDirectory::AppConfig)
                .ok()
                .map(|p| p.to_string_lossy().to_string())
        };
        return Some(StartupError {
            kind: StartupErrorKind::DbConnect,
            version: env!("CARGO_PKG_VERSION").to_string(),
            title: "数据库读取失败".to_string(),
            message: "数据库连接已建立，但初始化读取应用数据时失败，请检查数据库连接稳定性或数据表完整性。".to_string(),
            detail: err.to_string(),
            config_path,
            db_type: Some(config.database_type),
            db_target,
        });
    }

    let cache_handle = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        let res = cache_svc::init(&cache_handle).await;
        if res.is_err() {
            tracing::error!("缓存初始化失败: {:#?}", res);
        }
        let res = cache_svc::clean_plan(&cache_handle).await;
        if res.is_err() {
            tracing::error!("清理缓存计划失败: {:#?}", res);
        }
    });

    #[cfg(desktop)]
    if app_handle.try_state::<updater_svc::UpdaterState>().is_none() {
        app_handle
            .plugin(tauri_plugin_updater::Builder::new().build())
            .unwrap_or_else(|err| tracing::error!("Updater plugin error: {}", err));
        app_handle.manage(updater_svc::UpdaterState::default());
    }

    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            app_http_get_proxy_location, app_http_get_reverse_proxy_location, app_http_get_emby_icon_library,
            emby_get_server_info, emby_authenticate_by_name, emby_logout, emby_search, emby_get_continue_play_list, emby_get_favorite_list, emby_get_media_library_list, emby_get_media_library_child_latest, emby_get_media_library_child, emby_count, emby_items, emby_seasons, emby_episodes, emby_star, emby_unstar, emby_played, emby_unplayed, emby_hide_from_resume,
            get_proxy_server, list_all_proxy_server, add_proxy_server, update_proxy_server, delete_proxy_server,
            list_all_reverse_proxy_server, add_reverse_proxy_server, update_reverse_proxy_server, delete_reverse_proxy_server,
            page_play_history, update_play_history,
            get_global_config, list_all_global_config, add_global_config, update_global_config, delete_global_config,
            get_emby_server, list_all_emby_server, add_emby_server, update_emby_server, defer_emby_server_order, update_emby_server_order, delete_emby_server,
            get_emby_line, list_all_emby_line, add_emby_line, update_emby_line, update_line_emby_server_name, delete_line_by_emby_server_id, delete_emby_line,
            list_all_emby_icon_library, add_emby_icon_library, update_emby_icon_library, delete_emby_icon_library,
            begin_page_request_scope, cancel_page_request_scope, get_startup_error, retry_startup, get_sys_info, call_player, go_trakt_auth, go_simkl_auth, open_url, check_update, install_update, restart_app, get_runtime_config, clean_emby_image_cache, clean_icon_cache, open_folder
        ])
        .setup(|app| {
            let startup_error = tauri::async_runtime::block_on(try_init_app(app.handle()));
            app.manage(StartupState {
                error: RwLock::new(startup_error),
                init_lock: tauri::async_runtime::Mutex::new(()),
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    #[cfg(target_os = "linux")]
    let restart_env = app.env();

    let exit_code = app.run_return(|app_handle, event| {
        match event {
            tauri::RunEvent::Exit => {
                tracing::debug!("Application exiting, closing database connections...");
                if let Some(state) = app_handle.try_state::<AppState>() {
                    tauri::async_runtime::block_on(state.db_pool.close());
                    tracing::debug!("Database connection closed successfully");
                }
            }
            _ => {}
        }
    });

    #[cfg(target_os = "linux")]
    if LINUX_EXEC_RESTART.load(Ordering::SeqCst) {
        use std::os::unix::process::CommandExt;
        if let Ok(path) = tauri::process::current_binary(&restart_env) {
            let err = std::process::Command::new(path)
                .args(restart_env.args_os.iter().skip(1))
                .exec();
            eprintln!("failed to exec restart app: {}", err);
        }
    }

    std::process::exit(exit_code);
}
