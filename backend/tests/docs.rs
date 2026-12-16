mod common;

use axum::http::StatusCode;
use common::TestApp;
use sqlx::PgPool;

#[sqlx::test]
async fn openapi_lists_every_endpoint(db: PgPool) {
    let app = TestApp::new(db).await;
    let (status, api) = app.send("GET", "/openapi.json", None, None).await;
    assert_eq!(status, StatusCode::OK);
    for (method, path) in [
        ("post", "/seed/users"),
        ("post", "/auth/login"),
        ("get", "/dev/email-logs/latest"),
        ("post", "/auth/verify-2fa"),
        ("get", "/tasks"),
        ("post", "/tasks"),
        ("post", "/tasks/assign"),
        ("get", "/tasks/view-my-tasks"),
    ] {
        assert!(api["paths"][path][method].is_object(), "{method} {path}");
    }
}
