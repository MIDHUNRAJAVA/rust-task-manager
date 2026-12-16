use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tokio::task::spawn_blocking;
use utoipa::{OpenApi, ToSchema};
use uuid::Uuid;

use crate::{
    config::Config,
    email,
    error::{AppError, AppJson, AppResult},
    jwt::issue_token,
    state::AppState,
};

const MAX_CODE_ATTEMPTS: i32 = 5;

#[derive(OpenApi)]
#[openapi(paths(seed_users, login, email::latest_email_log, verify_2fa))]
pub struct AuthApi;

pub fn router(config: &Config) -> Router<AppState> {
    let router = Router::new()
        .route("/auth/login", post(login))
        .route("/auth/verify-2fa", post(verify_2fa));

    if config.enable_dev_endpoints {
        router
            .route("/seed/users", post(seed_users))
            .route("/dev/email-logs/latest", get(email::latest_email_log))
    } else {
        router
    }
}

/// A user as returned by the API. The password hash is deliberately not part of it.
#[derive(Serialize, FromRow, ToSchema)]
struct UserResponse {
    id: Uuid,
    full_name: String,
    email: String,
    role: String,
}

#[derive(Serialize, ToSchema)]
struct SeedResponse {
    users: Vec<UserResponse>,
}

#[derive(Deserialize, ToSchema)]
struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Serialize, ToSchema)]
struct LoginResponse {
    login_challenge_id: Uuid,
    expires_in_seconds: i64,
    message: &'static str,
}

#[derive(Deserialize, ToSchema)]
struct VerifyRequest {
    login_challenge_id: Uuid,
    code: String,
}

#[derive(Serialize, ToSchema)]
struct TokenResponse {
    access_token: String,
    token_type: &'static str,
    expires_in_seconds: i64,
    user: UserResponse,
}

/// Create Admin and James Bond (development only)
#[utoipa::path(post, path = "/seed/users", tag = "Auth", responses(
    (status = 200, description = "Both users; existing ones are left unchanged", body = SeedResponse),
))]
async fn seed_users(State(state): State<AppState>) -> AppResult<Json<SeedResponse>> {
    let config = &state.config;
    let (admin_password, staff_password) =
        (&config.seed_admin_password, &config.seed_staff_password);
    if admin_password.is_empty() || staff_password.is_empty() {
        return Err(AppError::BadRequest(
            "SEED_ADMIN_PASSWORD and SEED_STAFF_PASSWORD must be set".into(),
        ));
    }

    let mut users = Vec::new();
    for (full_name, email, password, role) in [
        ("Admin", &config.seed_admin_email, admin_password, "admin"),
        (
            "James Bond",
            &config.seed_staff_email,
            staff_password,
            "staff",
        ),
    ] {
        sqlx::query(
            "INSERT INTO users (full_name, email, hashed_password, role)
             VALUES ($1, $2, $3, $4) ON CONFLICT (email) DO NOTHING",
        )
        .bind(full_name)
        .bind(email)
        .bind(hash_secret(password.clone()).await?)
        .bind(role)
        .execute(&state.db)
        .await?;

        let user = sqlx::query_as("SELECT id, full_name, email, role FROM users WHERE email = $1")
            .bind(email)
            .fetch_one(&state.db)
            .await?;
        users.push(user);
    }
    Ok(Json(SeedResponse { users }))
}

/// Step one of login: checks the password, then emails a one-time code.
#[utoipa::path(post, path = "/auth/login", tag = "Auth", request_body = LoginRequest, responses(
    (status = 200, description = "Challenge created; no JWT yet", body = LoginResponse),
    (status = 401, description = "Invalid email or password"),
))]
async fn login(
    State(state): State<AppState>,
    AppJson(body): AppJson<LoginRequest>,
) -> AppResult<Json<LoginResponse>> {
    let invalid = || AppError::Unauthorized("invalid email or password".into());
    let email = body.email.trim().to_lowercase();

    let (user_id, hashed_password): (Uuid, String) =
        sqlx::query_as("SELECT id, hashed_password FROM users WHERE email = $1")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(invalid)?;
    if !verify_secret(body.password, hashed_password).await? {
        return Err(invalid());
    }

    let code = format!("{:06}", rand::random_range(0..1_000_000));
    let login_challenge_id = Uuid::new_v4();
    let expires_in_seconds = state.config.two_factor_ttl_seconds;
    sqlx::query(
        "INSERT INTO login_challenges (id, user_id, code_hash, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(secs => $4))",
    )
    .bind(login_challenge_id)
    .bind(user_id)
    .bind(hash_secret(code.clone()).await?)
    .bind(expires_in_seconds)
    .execute(&state.db)
    .await?;

    email::send_login_code(&state, login_challenge_id, &email, &code).await?;

    Ok(Json(LoginResponse {
        login_challenge_id,
        expires_in_seconds,
        message: "A verification code has been sent to your email",
    }))
}

/// Step two of login: exchanges a valid one-time code for a JWT.
#[utoipa::path(post, path = "/auth/verify-2fa", tag = "Auth", request_body = VerifyRequest, responses(
    (status = 200, description = "JWT issued", body = TokenResponse),
    (status = 401, description = "Wrong, expired or used code, or more than 5 attempts"),
))]
async fn verify_2fa(
    State(state): State<AppState>,
    AppJson(body): AppJson<VerifyRequest>,
) -> AppResult<Json<TokenResponse>> {
    let invalid = || AppError::Unauthorized("invalid or expired code".into());

    // The attempt is counted before the code is checked, so parallel guesses cannot get past
    // the limit.
    let (user_id, code_hash): (Uuid, String) = sqlx::query_as(
        "UPDATE login_challenges SET attempts = attempts + 1
         WHERE id = $1 AND attempts < $2 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id, code_hash",
    )
    .bind(body.login_challenge_id)
    .bind(MAX_CODE_ATTEMPTS)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(invalid)?;
    if !verify_secret(body.code, code_hash).await? {
        return Err(invalid());
    }

    // Checking and marking in one statement means that only one of several parallel
    // requests with the correct code can succeed.
    let marked_used = sqlx::query(
        "UPDATE login_challenges SET used_at = now()
         WHERE id = $1 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(body.login_challenge_id)
    .execute(&state.db)
    .await?;
    if marked_used.rows_affected() == 0 {
        return Err(invalid());
    }

    let user: UserResponse =
        sqlx::query_as("SELECT id, full_name, email, role FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(&state.db)
            .await?;
    Ok(Json(TokenResponse {
        access_token: issue_token(&state.config, user.id, &user.email, &user.role)?,
        token_type: "Bearer",
        expires_in_seconds: state.config.jwt_ttl_seconds,
        user,
    }))
}

// Argon2 is slow on purpose, so passwords and codes are hashed on the blocking thread
// pool to keep the async workers free.

async fn hash_secret(secret: String) -> AppResult<String> {
    spawn_blocking(move || Argon2::default().hash_password(secret.as_bytes()))
        .await
        .map_err(internal)?
        .map(|hash| hash.to_string())
        .map_err(internal)
}

async fn verify_secret(secret: String, hash: String) -> AppResult<bool> {
    spawn_blocking(move || {
        let hash = PasswordHash::new(&hash).map_err(internal)?;
        Ok(Argon2::default()
            .verify_password(secret.as_bytes(), &hash)
            .is_ok())
    })
    .await
    .map_err(internal)?
}

fn internal(e: impl std::error::Error + Send + Sync + 'static) -> AppError {
    AppError::Internal(e.into())
}
