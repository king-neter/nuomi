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
    pub upload_dir: String,
    pub max_upload_size_mb: u64,
    pub log_filter: String,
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
            .field("upload_dir", &self.upload_dir)
            .field("max_upload_size_mb", &self.max_upload_size_mb)
            .field("log_filter", &self.log_filter)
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

        let app_port =
            get_or("APP_PORT", "8080")
                .parse::<u16>()
                .map_err(|e| ConfigError::Invalid {
                    name: "APP_PORT",
                    reason: e.to_string(),
                })?;

        let max_upload_size_mb =
            get_or("MAX_UPLOAD_SIZE_MB", "20")
                .parse::<u64>()
                .map_err(|e| ConfigError::Invalid {
                    name: "MAX_UPLOAD_SIZE_MB",
                    reason: e.to_string(),
                })?;

        Ok(Self {
            app_env: get_or("APP_ENV", "development"),
            app_host: get_or("APP_HOST", "127.0.0.1"),
            app_port,
            database_url: vars
                .get("DATABASE_URL")
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty()),
            redis_url: vars
                .get("REDIS_URL")
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty()),
            upload_dir: get_or("UPLOAD_DIR", "./storage/uploads"),
            max_upload_size_mb,
            log_filter: get_or("RUST_LOG", "info,tower_http=info"),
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
        assert_eq!(cfg.max_upload_size_mb, 20);
        assert_eq!(cfg.bind_addr(), "127.0.0.1:8080");
    }

    #[test]
    fn debug_output_redacts_connection_urls() {
        let mut vars = HashMap::new();
        vars.insert(
            "DATABASE_URL".to_owned(),
            "postgres://user:super_secret@localhost/db".to_owned(),
        );
        vars.insert(
            "REDIS_URL".to_owned(),
            "redis://:redis_secret@localhost:7890".to_owned(),
        );

        let cfg = AppConfig::from_map(&vars).expect("config should load");
        let debug_str = format!("{cfg:?}");
        assert!(!debug_str.contains("super_secret"));
        assert!(!debug_str.contains("redis_secret"));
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
}
