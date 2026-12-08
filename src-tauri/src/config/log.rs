use std::{str::FromStr, sync::OnceLock};

use tauri::Manager;
use time::UtcOffset;
use tracing_subscriber::{
    Registry,
    filter::{LevelFilter, Targets},
    fmt::time::OffsetTime,
    prelude::*,
    reload,
};

static LOG_RELOAD_HANDLE: OnceLock<reload::Handle<Targets, Registry>> = OnceLock::new();

fn build_targets(log_level: &str) -> Targets {
    let parsed_level = LevelFilter::from_str(log_level.trim()).unwrap_or(LevelFilter::INFO);
    Targets::new()
        .with_target("sqlx", parsed_level)
        .with_target("loemby_lib", parsed_level)
        .with_target("", LevelFilter::INFO)
}

pub fn update_level(log_level: &str) {
    if let Some(handle) = LOG_RELOAD_HANDLE.get() {
        let _ = handle.reload(build_targets(log_level));
    }
}

pub fn init(app: &tauri::AppHandle, log_level: &str) {
    if LOG_RELOAD_HANDLE.get().is_some() {
        update_level(log_level);
        return;
    }
    let Ok(local_data_dir) = app.path().resolve("", tauri::path::BaseDirectory::AppLocalData) else {
        return;
    };
    let logs_dir = local_data_dir.join("logs/");
    let Ok(file_appender) = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("loemby.log")
        .build(logs_dir)
    else {
        return;
    };
    let local_time = OffsetTime::new(
        UtcOffset::from_hms(8, 0, 0).unwrap(),
        time::format_description::parse_borrowed::<2>(
            "[year]-[month]-[day] [hour]:[minute]:[second].[subsecond digits:3]",
        )
        .unwrap(),
    );
    let (filter_layer, reload_handle) = reload::Layer::new(build_targets(log_level));
    let _ = LOG_RELOAD_HANDLE.set(reload_handle);
    let _ = tracing_subscriber::registry()
        .with(filter_layer)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stdout)
                .with_writer(std::io::stderr)
                .with_timer(local_time.clone())
                .with_line_number(true)
                .with_target(true)
                .with_thread_ids(true)
                .with_thread_names(true)
                .log_internal_errors(true),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(file_appender)
                .with_timer(local_time)
                .with_line_number(true)
                .with_target(true)
                .with_thread_ids(true)
                .with_thread_names(true)
                .log_internal_errors(true),
        )
        .try_init();
}
