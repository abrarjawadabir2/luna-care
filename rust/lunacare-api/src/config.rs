use std::env;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("Invalid environment configuration: {0}")]
    InvalidVar(String),
    #[error("Production environment cannot use development secrets.")]
    InsecureProductionSecrets,
    #[error("Persistent database adapter is required before production startup.")]
    MissingProductionDatabase,
    #[error("Health encryption key is required before production startup.")]
    MissingHealthEncryptionKey,
    #[error("Persistent database adapter and production storage readiness must be verified before production startup.")]
    UnverifiedProductionReadiness,
}

// Never derive Debug: this structure contains authentication and encryption keys.
#[derive(Clone)]
pub struct EnvConfig {
    pub port: u16,
    pub host: String,
    pub env_mode: String,
    pub jwt_secret: String,
    pub server_secret: String,
    pub internal_service_key: String,
    pub database_url: Option<String>,
    pub health_encryption_key: Option<String>,
    pub cors_origin: String,
    pub rust_inspector_path: String,
    pub ai_free_tier_limit: i32,
    pub ai_premium_tier_limit: i32,
    pub production_storage_verified: bool,
}

impl std::fmt::Debug for EnvConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvConfig")
            .field("env_mode", &self.env_mode)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("secrets", &"[REDACTED]")
            .finish()
    }
}

impl EnvConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    pub fn from_lookup<F>(mut get: F) -> Result<Self, ConfigError>
    where
        F: FnMut(&str) -> Option<String>,
    {
        let port = match get("PORT") {
            Some(v) if !v.trim().is_empty() => v
                .trim()
                .parse::<u16>()
                .map_err(|_| ConfigError::InvalidVar("PORT: must be a valid TCP port".into()))?,
            _ => 3000,
        };

        let env_mode = get("LUNACARE_ENV")
            .or_else(|| get("NODE_ENV"))
            .unwrap_or_else(|| "development".to_string());
        if !matches!(env_mode.as_str(), "development" | "production" | "test") {
            return Err(ConfigError::InvalidVar(
                "NODE_ENV: must be development, production, or test".into(),
            ));
        }

        let host = get("HOST").unwrap_or_else(|| "127.0.0.1".to_string());
        let jwt_secret = get("JWT_SECRET").unwrap_or_else(|| {
            "development_jwt_secret_key_must_be_long_and_secure_min_32_chars".to_string()
        });
        if jwt_secret.len() < 32 {
            return Err(ConfigError::InvalidVar(
                "JWT_SECRET: must be at least 32 characters".into(),
            ));
        }

        let server_secret = get("SERVER_SECRET").unwrap_or_else(|| {
            "development_server_secret_for_purpose_separated_hmac_hashing".to_string()
        });
        if server_secret.len() < 32 {
            return Err(ConfigError::InvalidVar(
                "SERVER_SECRET: must be at least 32 characters".into(),
            ));
        }

        let internal_service_key = get("INTERNAL_SERVICE_KEY")
            .unwrap_or_else(|| "internal_dev_service_auth_key_16_chars".to_string());
        if internal_service_key.len() < 16 {
            return Err(ConfigError::InvalidVar(
                "INTERNAL_SERVICE_KEY: must be at least 16 characters".into(),
            ));
        }

        let database_url = get("DATABASE_URL").filter(|v| !v.trim().is_empty());
        let health_encryption_key = get("HEALTH_ENCRYPTION_KEY").filter(|v| !v.trim().is_empty());
        let cors_origin = get("CORS_ORIGIN").unwrap_or_else(|| "http://localhost:3000".to_string());
        let rust_inspector_path = get("RUST_INSPECTOR_PATH")
            .unwrap_or_else(|| "./backend-rust/target/debug/file-inspector".to_string());

        let ai_free_tier_limit = get("AI_FREE_TIER_LIMIT")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(20);
        let ai_premium_tier_limit = get("AI_PREMIUM_TIER_LIMIT")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(200);
        let production_storage_verified = get("PRODUCTION_STORAGE_VERIFIED")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        let cfg = Self {
            port,
            host,
            env_mode,
            jwt_secret,
            server_secret,
            internal_service_key,
            database_url,
            health_encryption_key,
            cors_origin,
            rust_inspector_path,
            ai_free_tier_limit,
            ai_premium_tier_limit,
            production_storage_verified,
        };
        cfg.validate_production_guard()?;
        Ok(cfg)
    }

    pub fn validate_production_guard(&self) -> Result<(), ConfigError> {
        if self.env_mode == "production" {
            let jwt_lower = self.jwt_secret.to_ascii_lowercase();
            let srv_lower = self.server_secret.to_ascii_lowercase();
            let int_lower = self.internal_service_key.to_ascii_lowercase();
            if jwt_lower.contains("development")
                || jwt_lower.contains("placeholder")
                || srv_lower.contains("development")
                || srv_lower.contains("placeholder")
                || int_lower.contains("internal_dev")
                || int_lower.contains("development")
                || int_lower.contains("placeholder")
            {
                return Err(ConfigError::InsecureProductionSecrets);
            }
            if self.database_url.is_none() {
                return Err(ConfigError::MissingProductionDatabase);
            }
            if self.health_encryption_key.is_none() {
                return Err(ConfigError::MissingHealthEncryptionKey);
            }
            if !self.production_storage_verified {
                return Err(ConfigError::UnverifiedProductionReadiness);
            }
        }
        Ok(())
    }
}
