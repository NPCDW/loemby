use std::{path::PathBuf, str::FromStr};

use serde_inline_default::serde_inline_default;

use crate::{
    config::app_state::{StartupError, StartupErrorKind},
    util::file_util,
};
use serde::{Deserialize, Serialize};
use tauri::Manager;
use tracing_subscriber::filter::LevelFilter;

#[serde_inline_default]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde_inline_default("info".to_string())]
    pub log_level: String,
    #[serde_inline_default("sqlite".to_string())]
    pub database_type: String,
    #[serde_inline_default("".to_string())]
    pub database_url: String,
}

const APP_CONFIG_PATH: &'static str = "config/app-config.json";
const RESOURCES_CONFIG_PATH: &'static str = "resources/config/app-config.default.json";

pub fn resolve_config_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path()
        .resolve("", tauri::path::BaseDirectory::AppConfig)
        .ok()
        .map(|dir| dir.join(APP_CONFIG_PATH))
}

pub fn parse_and_validate_config(content: &str) -> Result<Config, String> {
    let config: Config =
        serde_json::from_str(content).map_err(|err| format!("JSON 格式解析失败: {}", err))?;

    if LevelFilter::from_str(config.log_level.trim()).is_err() {
        return Err(format!(
            "无效的日志等级 log_level: \"{}\"（可选值: trace, debug, info, warn, error, off）",
            config.log_level
        ));
    }

    if !matches!(config.database_type.as_str(), "sqlite" | "postgres") {
        return Err(format!(
            "无效的数据库类型 database_type: \"{}\"（仅支持 sqlite 或 postgres）",
            config.database_type
        ));
    }

    Ok(config)
}

fn build_config_error(
    title: &str,
    message: &str,
    detail: String,
    config_path: Option<String>,
) -> StartupError {
    StartupError {
        kind: StartupErrorKind::ConfigFormat,
        version: env!("CARGO_PKG_VERSION").to_string(),
        title: title.to_string(),
        message: message.to_string(),
        detail,
        config_path,
        db_type: None,
        db_target: None,
    }
}

pub fn get_config(app: &tauri::AppHandle) -> Result<Config, StartupError> {
    let config_dir = app
        .path()
        .resolve("", tauri::path::BaseDirectory::AppConfig)
        .map_err(|err| {
            build_config_error(
                "配置文件路径获取失败",
                "无法解析应用配置目录路径，请检查系统环境与目录权限。",
                err.to_string(),
                None,
            )
        })?;
    let config_path = config_dir.join(APP_CONFIG_PATH);
    let config_path_str = Some(config_path.to_string_lossy().to_string());

    if !config_path.exists() {
        if let Some(parent) = config_path.parent() {
            file_util::mkdir(parent).map_err(|err| {
                build_config_error(
                    "配置文件初始化失败",
                    "无法创建应用配置目录，请检查配置目录读写权限。",
                    err.to_string(),
                    config_path_str.clone(),
                )
            })?;
        }
        let resource_path = app
            .path()
            .resolve(RESOURCES_CONFIG_PATH, tauri::path::BaseDirectory::Resource)
            .map_err(|err| {
                build_config_error(
                    "配置文件初始化失败",
                    "无法定位内置默认配置文件资源，请尝试重新安装应用。",
                    err.to_string(),
                    config_path_str.clone(),
                )
            })?;
        file_util::copy(&resource_path, &config_path).map_err(|err| {
            build_config_error(
                "配置文件初始化失败",
                "无法写入默认配置文件 app-config.json，请检查磁盘空间与目录权限。",
                err.to_string(),
                config_path_str.clone(),
            )
        })?;
    }

    let content = file_util::read_file(&config_path).map_err(|err| {
        build_config_error(
            "配置文件读取失败",
            "无法读取配置文件 app-config.json，请检查文件权限或文件编码（需为 UTF-8）。",
            err.to_string(),
            config_path_str.clone(),
        )
    })?;

    parse_and_validate_config(&content).map_err(|detail| {
        build_config_error(
            "配置文件格式错误",
            "应用配置文件 app-config.json 格式不正确或包含无效配置项，请修正后重启应用（也可备份后删除该文件以恢复默认配置）。",
            detail,
            config_path_str,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_default_config_parses() {
        let cfg = parse_and_validate_config(
            r#"{"log_level": "info", "database_type": "sqlite", "database_url": ""}"#,
        )
        .unwrap();
        assert_eq!(cfg.log_level, "info");
        assert_eq!(cfg.database_type, "sqlite");
        assert_eq!(cfg.database_url, "");
    }

    #[test]
    fn partial_json_uses_inline_defaults() {
        let cfg = parse_and_validate_config(r#"{}"#).unwrap();
        assert_eq!(cfg.log_level, "info");
        assert_eq!(cfg.database_type, "sqlite");
    }

    #[test]
    fn malformed_json_returns_format_error() {
        let err = parse_and_validate_config(r#"{"log_level": "info",}"#).unwrap_err();
        assert!(err.contains("JSON 格式解析失败"));
    }

    #[test]
    fn invalid_log_level_returns_validation_error() {
        let err = parse_and_validate_config(r#"{"log_level": "verbose"}"#).unwrap_err();
        assert!(err.contains("log_level"));
    }

    #[test]
    fn invalid_database_type_returns_validation_error() {
        let err = parse_and_validate_config(r#"{"database_type": "mysql"}"#).unwrap_err();
        assert!(err.contains("database_type"));
    }
}
