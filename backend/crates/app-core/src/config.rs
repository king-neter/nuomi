//! 应用运行配置（从进程环境变量读取，Debug 输出自动对密码/密钥脱敏）。

use std::collections::HashMap;
use std::env;
use std::fmt;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("环境变量 {0} 缺失")]
    Missing(&'static str),

    #[error("环境变量 {name} 格式无效: {reason}")]
    Invalid { name: &'static str, reason: String },
}

#[derive(Clone)]
pub struct AppConfig {
    pub app_env: String,
    pub app_host: String,
    pub app_port: u16,
    pub database_url: Option<String>,
    pub redis_url: Option<String>,
    pub jwt_access_secret: Option<String>,
    pub jwt_refresh_secret: Option<String>,
    pub jwt_access_ttl_seconds: u64,
    pub jwt_refresh_ttl_seconds: u64,
    pub cors_allowed_origins: Vec<String>,
    pub log_filter: String,
    pub log_format: String,
    pub log_dir: Option<String>,
    pub internal_service_token: Option<String>,
    pub identity_service_url: String,
    pub dict_service_url: String,
    pub workflow_service_url: String,
    pub business_service_url: String,
    pub identity_service_port: u16,
    pub dict_service_port: u16,
    pub workflow_service_port: u16,
    pub business_service_port: u16,
    pub bootstrap_admin_user: Option<String>,
    pub bootstrap_admin_password: Option<String>,
    pub bootstrap_admin_real_name: String,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("app_env", &self.app_env)
            .field("app_host", &self.app_host)
            .field("app_port", &self.app_port)
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "[REDACTED]"),
            )
            .field("redis_url", &self.redis_url.as_ref().map(|_| "[REDACTED]"))
            .field(
                "jwt_access_secret",
                &self.jwt_access_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .field(
                "jwt_refresh_secret",
                &self.jwt_refresh_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .field("jwt_access_ttl_seconds", &self.jwt_access_ttl_seconds)
            .field("jwt_refresh_ttl_seconds", &self.jwt_refresh_ttl_seconds)
            .field("cors_allowed_origins", &self.cors_allowed_origins)
            .field("log_filter", &self.log_filter)
            .field("log_format", &self.log_format)
            .field("log_dir", &self.log_dir)
            .field(
                "internal_service_token",
                &self.internal_service_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("identity_service_url", &self.identity_service_url)
            .field("dict_service_url", &self.dict_service_url)
            .field("workflow_service_url", &self.workflow_service_url)
            .field("business_service_url", &self.business_service_url)
            .field("identity_service_port", &self.identity_service_port)
            .field("dict_service_port", &self.dict_service_port)
            .field("workflow_service_port", &self.workflow_service_port)
            .field("business_service_port", &self.business_service_port)
            .field(
                "bootstrap_admin_password",
                &self.bootstrap_admin_password.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        let vars: HashMap<String, String> = env::vars().collect();
        Self::from_map(&vars)
    }

    pub fn from_map(vars: &HashMap<String, String>) -> Result<Self, ConfigError> {
        let get_or = |key: &str, default: &str| {
            vars.get(key)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| default.to_owned())
        };
        let get_opt = |key: &str| {
            vars.get(key)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };

        let app_port =
            get_or("APP_PORT", "8080")
                .parse::<u16>()
                .map_err(|e| ConfigError::Invalid {
                    name: "APP_PORT",
                    reason: e.to_string(),
                })?;

        let jwt_access_ttl_seconds = get_or("JWT_ACCESS_TTL_SECONDS", "900")
            .parse::<u64>()
            .map_err(|e| ConfigError::Invalid {
                name: "JWT_ACCESS_TTL_SECONDS",
                reason: e.to_string(),
            })?;

        let jwt_refresh_ttl_seconds = get_or("JWT_REFRESH_TTL_SECONDS", "604800")
            .parse::<u64>()
            .map_err(|e| ConfigError::Invalid {
                name: "JWT_REFRESH_TTL_SECONDS",
                reason: e.to_string(),
            })?;

        let cors_allowed_origins = get_or(
            "CORS_ALLOWED_ORIGINS",
            "http://127.0.0.1:5173,http://127.0.0.1:5174",
        )
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(ToOwned::to_owned)
        .collect();

        let log_format = get_or("LOG_FORMAT", "text").to_ascii_lowercase();
        if !matches!(log_format.as_str(), "text" | "pretty" | "json") {
            return Err(ConfigError::Invalid {
                name: "LOG_FORMAT",
                reason: format!("仅支持 text / pretty / json，当前值: {log_format}"),
            });
        }

        let log_dir_raw = get_or("LOG_DIR", "./logs");
        let log_dir = match log_dir_raw.to_ascii_lowercase().as_str() {
            "off" | "none" | "false" => None,
            _ => Some(log_dir_raw),
        };

        let parse_port = |key: &'static str, default: &str| -> Result<u16, ConfigError> {
            get_or(key, default)
                .parse::<u16>()
                .map_err(|e| ConfigError::Invalid {
                    name: key,
                    reason: e.to_string(),
                })
        };

        let identity_service_port = parse_port("IDENTITY_SERVICE_PORT", "8081")?;
        let dict_service_port = parse_port("DICT_SERVICE_PORT", "8082")?;
        let workflow_service_port = parse_port("WORKFLOW_SERVICE_PORT", "8083")?;
        let business_service_port = parse_port("BUSINESS_SERVICE_PORT", "8084")?;

        Ok(Self {
            app_env: get_or("APP_ENV", "development"),
            app_host: get_or("APP_HOST", "127.0.0.1"),
            app_port,
            database_url: get_opt("DATABASE_URL"),
            redis_url: get_opt("REDIS_URL"),
            jwt_access_secret: get_opt("JWT_ACCESS_SECRET"),
            jwt_refresh_secret: get_opt("JWT_REFRESH_SECRET"),
            jwt_access_ttl_seconds,
            jwt_refresh_ttl_seconds,
            cors_allowed_origins,
            log_filter: get_or("RUST_LOG", "info,tower_http=info"),
            log_format,
            log_dir,
            internal_service_token: get_opt("INTERNAL_SERVICE_TOKEN"),
            identity_service_url: get_or("IDENTITY_SERVICE_URL", "http://127.0.0.1:8081"),
            dict_service_url: get_or("DICT_SERVICE_URL", "http://127.0.0.1:8082"),
            workflow_service_url: get_or("WORKFLOW_SERVICE_URL", "http://127.0.0.1:8083"),
            business_service_url: get_or("BUSINESS_SERVICE_URL", "http://127.0.0.1:8084"),
            identity_service_port,
            dict_service_port,
            workflow_service_port,
            business_service_port,
            bootstrap_admin_user: get_opt("BOOTSTRAP_ADMIN_USER"),
            bootstrap_admin_password: get_opt("BOOTSTRAP_ADMIN_PASSWORD"),
            bootstrap_admin_real_name: get_or("BOOTSTRAP_ADMIN_REAL_NAME", "系统管理员"),
        })
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.app_host, self.app_port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_when_env_is_empty() {
        let cfg = AppConfig::from_map(&HashMap::new()).expect("defaults should load");
        assert_eq!(cfg.app_env, "development");
        assert_eq!(cfg.app_host, "127.0.0.1");
        assert_eq!(cfg.app_port, 8080);
        assert_eq!(cfg.jwt_access_ttl_seconds, 900);
        assert_eq!(cfg.log_format, "text");
        assert_eq!(cfg.log_dir.as_deref(), Some("./logs"));
        assert_eq!(cfg.bind_addr(), "127.0.0.1:8080");
    }

    #[test]
    fn debug_output_redacts_secrets() {
        let mut vars = HashMap::new();
        vars.insert(
            "DATABASE_URL".to_owned(),
            "postgres://user:super_secret@localhost/db".to_owned(),
        );
        vars.insert(
            "REDIS_URL".to_owned(),
            "redis://:redis_secret@localhost:7890".to_owned(),
        );
        vars.insert("JWT_ACCESS_SECRET".to_owned(), "jwt_secret_1".to_owned());
        vars.insert("JWT_REFRESH_SECRET".to_owned(), "jwt_secret_2".to_owned());
        vars.insert(
            "INTERNAL_SERVICE_TOKEN".to_owned(),
            "internal_secret_tok".to_owned(),
        );
        vars.insert(
            "BOOTSTRAP_ADMIN_PASSWORD".to_owned(),
            "admin_secret_pw".to_owned(),
        );

        let cfg = AppConfig::from_map(&vars).expect("config should load");
        let debug_str = format!("{cfg:?}");
        for forbidden in [
            "super_secret",
            "redis_secret",
            "jwt_secret_1",
            "jwt_secret_2",
            "internal_secret_tok",
            "admin_secret_pw",
        ] {
            assert!(!debug_str.contains(forbidden));
        }
        assert!(debug_str.contains("[REDACTED]"));
    }

    #[test]
    fn rejects_invalid_port() {
        let mut vars = HashMap::new();
        vars.insert("APP_PORT".to_owned(), "not-a-port".to_owned());
        let err = AppConfig::from_map(&vars).expect_err("should reject invalid port");
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "APP_PORT",
                ..
            }
        ));
    }

    #[test]
    fn parses_log_format_and_dir_options() {
        let mut vars = HashMap::new();
        vars.insert("LOG_FORMAT".to_owned(), "JSON".to_owned());
        vars.insert("LOG_DIR".to_owned(), "off".to_owned());
        let cfg = AppConfig::from_map(&vars).expect("valid log config");
        assert_eq!(cfg.log_format, "json");
        assert!(cfg.log_dir.is_none());

        vars.insert("LOG_FORMAT".to_owned(), "xml".to_owned());
        let err = AppConfig::from_map(&vars).expect_err("should reject invalid log format");
        assert!(matches!(
            err,
            ConfigError::Invalid {
                name: "LOG_FORMAT",
                ..
            }
        ));
    }
}
