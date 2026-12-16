mod common;

use axum::http::StatusCode;
use common::TestApp;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Seeds the users and logs in as the admin. Returns the login response.
async fn seed_and_login(app: &TestApp) -> Value {
    let (status, _) = app.send("POST", "/seed/users", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let config = &app.state.config;
    let (status, body) = login(app, &config.seed_admin_email, &config.seed_admin_password).await;
    assert_eq!(status, StatusCode::OK);
    body
}

async fn login(app: &TestApp, email: &str, password: &str) -> (StatusCode, Value) {
    let body = json!({ "email": email, "password": password });
    app.send("POST", "/auth/login", None, Some(body)).await
}

async fn latest_code(app: &TestApp) -> String {
    let path = format!(
        "/dev/email-logs/latest?email={}",
        app.state.config.seed_admin_email
    );
    let (status, body) = app.send("GET", &path, None, None).await;
    assert_eq!(status, StatusCode::OK);
    body["code"].as_str().unwrap().to_string()
}

async fn verify(app: &TestApp, login: &Value, code: &str) -> (StatusCode, Value) {
    let body = json!({ "login_challenge_id": login["login_challenge_id"], "code": code });
    app.send("POST", "/auth/verify-2fa", None, Some(body)).await
}

#[sqlx::test]
async fn seeding_creates_both_users_once(db: PgPool) {
    let app = TestApp::new(db).await;
    let (status, first) = app.send("POST", "/seed/users", None, None).await;
    assert_eq!(status, StatusCode::OK);
    let users = first["users"].as_array().unwrap();
    assert_eq!(users.len(), 2);
    assert_eq!(users[0]["full_name"], "Admin");
    assert_eq!(users[0]["role"], "admin");
    assert_eq!(users[1]["full_name"], "James Bond");
    assert_eq!(users[1]["role"], "staff");
    assert!(users.iter().all(|u| u.get("hashed_password").is_none()));

    let (status, second) = app.send("POST", "/seed/users", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first, second);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[sqlx::test]
async fn seeding_needs_configured_passwords(db: PgPool) {
    let app = TestApp::new(db.clone()).await;
    let mut config = (*app.state.config).clone();
    config.seed_staff_password = String::new();
    let app = TestApp::with_config(db, config).await;
    let (status, _) = app.send("POST", "/seed/users", None, None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn login_returns_a_challenge_and_no_jwt(db: PgPool) {
    let app = TestApp::new(db).await;
    let body = seed_and_login(&app).await;
    assert!(body["login_challenge_id"].is_string());
    assert_eq!(
        body["expires_in_seconds"],
        app.state.config.two_factor_ttl_seconds
    );
    assert!(body.get("access_token").is_none());
}

#[sqlx::test]
async fn bad_credentials_give_the_same_401(db: PgPool) {
    let app = TestApp::new(db).await;
    seed_and_login(&app).await;
    let wrong_password = login(&app, &app.state.config.seed_admin_email, "nope").await;
    let unknown_email = login(&app, "nobody@example.com", "nope").await;
    assert_eq!(wrong_password.0, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password, unknown_email);
}

#[sqlx::test]
async fn correct_code_returns_a_usable_jwt_only_once(db: PgPool) {
    let app = TestApp::new(db).await;
    let login = seed_and_login(&app).await;
    let code = latest_code(&app).await;

    let (status, body) = verify(&app, &login, &code).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["user"]["role"], "admin");
    let token = body["access_token"].as_str();
    let (status, _) = app.send("GET", "/tasks/view-my-tasks", token, None).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = verify(&app, &login, &code).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn parallel_correct_codes_yield_one_jwt(db: PgPool) {
    let app = TestApp::new(db).await;
    let login = seed_and_login(&app).await;
    let code = latest_code(&app).await;
    let (a, b) = tokio::join!(verify(&app, &login, &code), verify(&app, &login, &code));
    let mut statuses = [a.0, b.0];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::UNAUTHORIZED]);
}

#[sqlx::test]
async fn expired_code_is_rejected(db: PgPool) {
    let app = TestApp::new(db).await;
    let login = seed_and_login(&app).await;
    let code = latest_code(&app).await;
    sqlx::query("UPDATE login_challenges SET expires_at = now() - interval '1 second'")
        .execute(&app.state.db)
        .await
        .unwrap();
    let (status, _) = verify(&app, &login, &code).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn wrong_code_is_rejected(db: PgPool) {
    let app = TestApp::new(db).await;
    let login = seed_and_login(&app).await;
    let code = latest_code(&app).await;
    let wrong = if code == "000000" { "111111" } else { "000000" };
    let (status, _) = verify(&app, &login, wrong).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn correct_code_is_rejected_after_five_wrong_ones(db: PgPool) {
    let app = TestApp::new(db).await;
    let login = seed_and_login(&app).await;
    let code = latest_code(&app).await;
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        let (status, _) = verify(&app, &login, wrong).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, _) = verify(&app, &login, &code).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn login_email_ignores_case(db: PgPool) {
    let app = TestApp::new(db).await;
    seed_and_login(&app).await;
    let config = &app.state.config;
    let email = format!(" {} ", config.seed_admin_email.to_uppercase());
    let (status, _) = login(&app, &email, &config.seed_admin_password).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn code_is_not_stored_in_plain_text(db: PgPool) {
    let app = TestApp::new(db).await;
    seed_and_login(&app).await;
    let code = latest_code(&app).await;
    // Ids and timestamps are left out because they could contain the digits by chance.
    let stored: String = sqlx::query_scalar(
        "SELECT (to_jsonb(c) - '{id,user_id,expires_at,created_at}'::text[])::text
             || (to_jsonb(e) - '{id,challenge_id,created_at}'::text[])::text
         FROM login_challenges c JOIN email_logs e ON e.challenge_id = c.id",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    assert!(stored.contains("$argon2id$"));
    assert!(!stored.contains(&code));
}

#[sqlx::test]
async fn dev_endpoints_are_404_when_disabled(db: PgPool) {
    let app = TestApp::new(db.clone()).await;
    let mut config = (*app.state.config).clone();
    config.enable_dev_endpoints = false;
    let app = TestApp::with_config(db, config).await;
    for (method, path) in [
        ("POST", "/seed/users"),
        ("GET", "/dev/email-logs/latest"),
        ("GET", "/docs"),
        ("GET", "/openapi.json"),
    ] {
        let (status, _) = app.send(method, path, None, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
