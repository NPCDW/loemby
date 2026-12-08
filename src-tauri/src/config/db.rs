use sqlx::{
    postgres::PgPoolOptions,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use tauri::Manager;

use crate::{
    config::{
        app_config::Config,
        app_state::{StartupError, StartupErrorKind},
    },
    util::file_util,
};

use super::db_pool::DbPool;

pub fn mask_database_url(raw_url: &str) -> String {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return "(未配置 database_url)".to_string();
    }
    if let Ok(mut parsed) = url::Url::parse(trimmed) {
        if parsed.password().is_some() {
            let _ = parsed.set_password(Some("******"));
        }
        return parsed.to_string();
    }
    if let Some((scheme, rest)) = trimmed.split_once("://") {
        if let Some((userinfo, host_part)) = rest.rsplit_once('@') {
            let masked_user = match userinfo.split_once(':') {
                Some((user, _)) => format!("{}:******", user),
                None => userinfo.to_string(),
            };
            return format!("{}://{}@{}", scheme, masked_user, host_part);
        }
    }
    trimmed.to_string()
}

pub async fn init(
    app: &tauri::AppHandle,
    config: &Config,
    config_path: Option<String>,
) -> Result<DbPool, StartupError> {
    let sqlite_db_path = if config.database_type != "postgres" {
        let version = env!("CARGO_PKG_VERSION").to_string();
        let db_dir = app
            .path()
            .resolve("", tauri::path::BaseDirectory::AppConfig)
            .map_err(|err| StartupError {
                kind: StartupErrorKind::DbConnect,
                version,
                title: "数据库连接失败".to_string(),
                message: "无法解析本地 SQLite 数据库存储目录，请检查系统目录与权限配置。".to_string(),
                detail: err.to_string(),
                config_path: config_path.clone(),
                db_type: Some("sqlite".to_string()),
                db_target: None,
            })?;
        Some(db_dir.join("db/loemby.db"))
    } else {
        None
    };

    init_pool(config, sqlite_db_path, config_path).await
}

pub async fn init_pool(
    config: &Config,
    sqlite_db_path: Option<std::path::PathBuf>,
    config_path: Option<String>,
) -> Result<DbPool, StartupError> {
    tracing::debug!("DB Pool Trying to Init");
    let version = env!("CARGO_PKG_VERSION").to_string();

    let pool = match config.database_type.as_str() {
        "postgres" => {
            let masked_url = mask_database_url(&config.database_url);
            let db_type = Some("postgres".to_string());
            let db_target = Some(masked_url.clone());
            tracing::debug!("Initializing PostgreSQL pool with URL: {}", masked_url);

            if config.database_url.trim().is_empty() {
                return Err(StartupError {
                    kind: StartupErrorKind::DbConnect,
                    version,
                    title: "数据库连接失败".to_string(),
                    message: "当前配置使用 PostgreSQL 数据库，但未填写 database_url 连接地址，请在配置文件 app-config.json 中补充后重启应用。".to_string(),
                    detail: "PostgreSQL database_url 为空".to_string(),
                    config_path,
                    db_type,
                    db_target,
                });
            }

            let pool = PgPoolOptions::new()
                .max_connections(5)
                .acquire_timeout(std::time::Duration::from_secs(10))
                .connect(&config.database_url)
                .await
                .map_err(|err| StartupError {
                    kind: StartupErrorKind::DbConnect,
                    version: version.clone(),
                    title: "数据库连接失败".to_string(),
                    message: "无法连接到 PostgreSQL 数据库，请检查数据库服务是否启动、网络是否可达，以及配置文件中的 database_url 是否正确。".to_string(),
                    detail: err.to_string(),
                    config_path: config_path.clone(),
                    db_type: db_type.clone(),
                    db_target: db_target.clone(),
                })?;

            tracing::debug!("PostgreSQL Pool Inited");

            if let Err(err) = sqlx::migrate!("./migrations/postgres").run(&pool).await {
                pool.close().await;
                return Err(StartupError {
                    kind: StartupErrorKind::DbMigration,
                    version,
                    title: "数据库迁移失败".to_string(),
                    message: "执行 PostgreSQL 数据库结构迁移时发生异常，应用无法继续启动。".to_string(),
                    detail: err.to_string(),
                    config_path,
                    db_type,
                    db_target,
                });
            }

            tracing::debug!("PostgreSQL migrations completed");

            DbPool::Postgres(pool)
        }
        "sqlite" | _ => {
            let db_type = Some("sqlite".to_string());
            let db_path = sqlite_db_path.ok_or_else(|| StartupError {
                kind: StartupErrorKind::DbConnect,
                version: version.clone(),
                title: "数据库连接失败".to_string(),
                message: "无法解析本地 SQLite 数据库文件路径。".to_string(),
                detail: "SQLite 数据库路径为空".to_string(),
                config_path: config_path.clone(),
                db_type: db_type.clone(),
                db_target: None,
            })?;
            let db_target = Some(db_path.to_string_lossy().to_string());

            file_util::create_file_if_not_exist(&db_path).map_err(|err| StartupError {
                kind: StartupErrorKind::DbConnect,
                version: version.clone(),
                title: "数据库连接失败".to_string(),
                message: "无法创建或访问本地 SQLite 数据库文件，请检查数据库目录的读写权限与磁盘空间。".to_string(),
                detail: err.to_string(),
                config_path: config_path.clone(),
                db_type: db_type.clone(),
                db_target: db_target.clone(),
            })?;

            let options = SqliteConnectOptions::new()
                .filename(db_path)
                .journal_mode(SqliteJournalMode::Wal)
                .create_if_missing(true)
                .foreign_keys(false);

            let pool = SqlitePoolOptions::new()
                .max_connections(5)
                .connect_with(options)
                .await
                .map_err(|err| StartupError {
                    kind: StartupErrorKind::DbConnect,
                    version: version.clone(),
                    title: "数据库连接失败".to_string(),
                    message: "无法打开或连接本地 SQLite 数据库，请检查数据库文件是否被其他进程占用、权限受限或已损坏。".to_string(),
                    detail: err.to_string(),
                    config_path: config_path.clone(),
                    db_type: db_type.clone(),
                    db_target: db_target.clone(),
                })?;

            tracing::debug!("SQLite Pool Inited");

            if let Err(err) = sqlx::migrate!("./migrations/sqlite").run(&pool).await {
                pool.close().await;
                return Err(StartupError {
                    kind: StartupErrorKind::DbMigration,
                    version,
                    title: "数据库迁移失败".to_string(),
                    message: "执行本地 SQLite 数据库结构迁移时发生异常，应用无法继续启动。".to_string(),
                    detail: err.to_string(),
                    config_path,
                    db_type,
                    db_target,
                });
            }

            tracing::debug!("SQLite migrations completed");

            DbPool::Sqlite(pool)
        }
    };

    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_valid_postgres_url_password() {
        assert_eq!(
            mask_database_url("postgres://admin:s3cr3t@127.0.0.1:5432/loemby"),
            "postgres://admin:******@127.0.0.1:5432/loemby"
        );
    }

    #[test]
    fn masks_malformed_url_password() {
        assert_eq!(
            mask_database_url("postgres://admin:s3cr3t@127.0.0.1:notaport/loemby"),
            "postgres://admin:******@127.0.0.1:notaport/loemby"
        );
    }

    #[test]
    fn handles_empty_or_passwordless_url() {
        assert_eq!(mask_database_url("  "), "(未配置 database_url)");
        assert_eq!(
            mask_database_url("postgres://admin@127.0.0.1:5432/loemby"),
            "postgres://admin@127.0.0.1:5432/loemby"
        );
    }

    #[tokio::test]
    async fn empty_postgres_url_returns_db_connect_error() {
        let cfg = Config {
            log_level: "info".to_string(),
            database_type: "postgres".to_string(),
            database_url: "".to_string(),
        };
        let err = init_pool(&cfg, None, Some("/tmp/app-config.json".to_string()))
            .await
            .err()
            .unwrap();
        assert_eq!(err.kind, StartupErrorKind::DbConnect);
        assert_eq!(err.db_type.as_deref(), Some("postgres"));
    }

    #[tokio::test]
    async fn unreachable_postgres_returns_db_connect_with_masked_password() {
        let cfg = Config {
            log_level: "info".to_string(),
            database_type: "postgres".to_string(),
            database_url: "postgres://user:topsecret@127.0.0.1:1/loemby".to_string(),
        };
        let err = init_pool(&cfg, None, None).await.err().unwrap();
        assert_eq!(err.kind, StartupErrorKind::DbConnect);
        assert_eq!(
            err.db_target.as_deref(),
            Some("postgres://user:******@127.0.0.1:1/loemby")
        );
    }

    fn remove_temp_sqlite_files(db_path: &std::path::Path) {
        let _ = std::fs::remove_file(db_path);
        let _ = std::fs::remove_file(format!("{}-wal", db_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", db_path.display()));
    }

    #[tokio::test]
    async fn corrupted_sqlite_file_returns_db_connect_error() {
        let db_path = std::env::temp_dir().join(format!(
            "loemby_corrupt_test_{}.db",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&db_path, b"not a valid sqlite header at all 1234567890").unwrap();
        let cfg = Config {
            log_level: "info".to_string(),
            database_type: "sqlite".to_string(),
            database_url: "".to_string(),
        };
        let err = init_pool(&cfg, Some(db_path.clone()), None)
            .await
            .err()
            .unwrap();
        remove_temp_sqlite_files(&db_path);
        assert_eq!(err.kind, StartupErrorKind::DbConnect);
    }

    #[tokio::test]
    async fn sqlite_future_migration_returns_db_migration_error() {
        let db_path = std::env::temp_dir().join(format!(
            "loemby_migration_test_{}.db",
            uuid::Uuid::new_v4()
        ));
        let cfg = Config {
            log_level: "info".to_string(),
            database_type: "sqlite".to_string(),
            database_url: "".to_string(),
        };
        // First run normal init + migrations
        let pool = init_pool(&cfg, Some(db_path.clone()), None).await.unwrap();
        if let DbPool::Sqlite(ref sqlite_pool) = pool {
            sqlx::query(
                "INSERT INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time) VALUES (9999999999, 'future_release', CURRENT_TIMESTAMP, 1, X'00', 1)"
            )
            .execute(sqlite_pool)
            .await
            .unwrap();
        }
        pool.close().await;

        // Re-initializing against DB migrated by a newer app version must return DbMigration
        let err = init_pool(&cfg, Some(db_path.clone()), None)
            .await
            .err()
            .unwrap();
        remove_temp_sqlite_files(&db_path);
        assert_eq!(err.kind, StartupErrorKind::DbMigration);
    }
}
