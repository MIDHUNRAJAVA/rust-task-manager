use std::sync::Arc;

use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use sqlx::PgPool;

use crate::{config::Config, error::BoxError};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: ConnectionManager,
    pub config: Arc<Config>,
}

impl AppState {
    pub async fn connect(config: Config) -> Result<Self, BoxError> {
        let db = PgPool::connect(&config.database_url).await?;
        // Without this, every request waits about 19 s on retries while Redis is down
        // before it falls back to the database.
        let redis_config = ConnectionManagerConfig::new().set_number_of_retries(0);
        let redis = redis::Client::open(config.redis_url.as_str())?
            .get_connection_manager_with_config(redis_config)
            .await?;
        Ok(Self {
            db,
            redis,
            config: Arc::new(config),
        })
    }
}
