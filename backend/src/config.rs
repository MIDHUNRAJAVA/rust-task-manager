use crate::error::BoxError;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub redis_url: String,
    pub bind_addr: String,
    pub jwt_secret: String,
    pub jwt_ttl_seconds: i64,
    pub two_factor_ttl_seconds: i64,
    pub cache_ttl_seconds: u64,
    pub enable_dev_endpoints: bool,
    pub seed_admin_email: String,
    pub seed_admin_password: String,
    pub seed_staff_email: String,
    pub seed_staff_password: String,
}

fn required(key: &str) -> Result<String, BoxError> {
    std::env::var(key).map_err(|_| format!("{key} must be set").into())
}

fn optional(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

impl Config {
    pub fn from_env() -> Result<Self, BoxError> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            redis_url: required("REDIS_URL")?,
            bind_addr: optional("BIND_ADDR", "127.0.0.1:8000"),
            jwt_secret: required("JWT_SECRET")?,
            jwt_ttl_seconds: optional("JWT_TTL_SECONDS", "3600").parse()?,
            two_factor_ttl_seconds: optional("TWO_FACTOR_TTL_SECONDS", "300").parse()?,
            cache_ttl_seconds: optional("CACHE_TTL_SECONDS", "60").parse()?,
            enable_dev_endpoints: optional("ENABLE_DEV_ENDPOINTS", "false").parse()?,
            seed_admin_email: optional("SEED_ADMIN_EMAIL", "admin@example.com").to_lowercase(),
            seed_admin_password: optional("SEED_ADMIN_PASSWORD", ""),
            seed_staff_email: optional("SEED_STAFF_EMAIL", "jamesbond@example.com").to_lowercase(),
            seed_staff_password: optional("SEED_STAFF_PASSWORD", ""),
        })
    }
}
