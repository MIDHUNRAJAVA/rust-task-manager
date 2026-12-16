//! Simulated email delivery. Every email is recorded in `email_logs` without its code.
//! In development the code is also printed to the console and kept in Redis until it
//! expires, so it can be read back through `GET /dev/email-logs/latest`.

use axum::{
    Json,
    extract::{Query, State},
};
use chrono::{DateTime, Utc};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

fn code_key(email_log_id: Uuid) -> String {
    format!("dev:email-code:{email_log_id}")
}

pub async fn send_login_code(
    state: &AppState,
    challenge_id: Uuid,
    to_email: &str,
    code: &str,
) -> AppResult<()> {
    let email_log_id: Uuid = sqlx::query_scalar(
        "INSERT INTO email_logs (challenge_id, to_email, subject)
         VALUES ($1, $2, 'Your login verification code') RETURNING id",
    )
    .bind(challenge_id)
    .bind(to_email)
    .fetch_one(&state.db)
    .await?;

    if state.config.enable_dev_endpoints {
        tracing::info!(to_email, code, "simulated login code email");
        let ttl = state.config.two_factor_ttl_seconds as u64;
        let mut redis = state.redis.clone();
        redis
            .set_ex::<_, _, ()>(code_key(email_log_id), code, ttl)
            .await?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct LatestEmailQuery {
    email: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct EmailLogResponse {
    to_email: String,
    subject: String,
    code: String,
    created_at: DateTime<Utc>,
}

/// Latest verification code (development only)
#[utoipa::path(get, path = "/dev/email-logs/latest", tag = "Auth",
    params(("email" = Option<String>, Query, description = "Only emails sent to this address")),
    responses(
        (status = 200, description = "Latest code", body = EmailLogResponse),
        (status = 404, description = "No email found, or its code has expired"),
    )
)]
pub async fn latest_email_log(
    State(state): State<AppState>,
    Query(query): Query<LatestEmailQuery>,
) -> AppResult<Json<EmailLogResponse>> {
    let (id, to_email, subject, created_at): (Uuid, String, String, DateTime<Utc>) =
        sqlx::query_as(
            "SELECT id, to_email, subject, created_at FROM email_logs
             WHERE $1::text IS NULL OR to_email = $1
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(query.email.map(|email| email.trim().to_lowercase()))
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::NotFound("no email found".into()))?;

    let code: Option<String> = state.redis.clone().get(code_key(id)).await?;
    Ok(Json(EmailLogResponse {
        to_email,
        subject,
        code: code.ok_or_else(|| AppError::NotFound("the latest code has expired".into()))?,
        created_at,
    }))
}
