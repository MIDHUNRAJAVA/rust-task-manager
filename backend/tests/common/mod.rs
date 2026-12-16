//! Shared helpers. Each `#[sqlx::test]` gets its own migrated database; Redis keys
//! contain random UUIDs, so tests can run in parallel.
#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use task_manager::{build_app, config::Config, jwt::issue_token, state::AppState};
use tower::ServiceExt;
use uuid::Uuid;

pub struct TestApp {
    pub router: Router,
    pub state: AppState,
}

impl TestApp {
    pub async fn new(db: PgPool) -> Self {
        dotenvy::dotenv().ok();
        let mut config = Config::from_env().expect("copy .env.example to .env first");
        config.enable_dev_endpoints = true;
        Self::with_config(db, config).await
    }

    pub async fn with_config(db: PgPool, config: Config) -> Self {
        let redis = redis::Client::open(config.redis_url.as_str())
            .unwrap()
            .get_connection_manager()
            .await
            .expect("Redis must be running: docker compose up -d");
        let state = AppState {
            db,
            redis,
            config: Arc::new(config),
        };
        Self {
            router: build_app(state.clone()),
            state,
        }
    }

    /// Sends a request and returns the status with the JSON body (`Null` if not JSON).
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(token) = token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let request = match body {
            Some(json) => request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// Inserts a user directly and returns its id and a valid JWT, skipping login.
    pub async fn user_with_token(&self, email: &str, role: &str) -> (Uuid, String) {
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO users (full_name, email, hashed_password, role)
             VALUES ($1, $1, 'unused', $2) RETURNING id",
        )
        .bind(email)
        .bind(role)
        .fetch_one(&self.state.db)
        .await
        .unwrap();
        let token = issue_token(&self.state.config, id, email, role).unwrap();
        (id, token)
    }
}
