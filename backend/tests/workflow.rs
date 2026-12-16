//! The assignment's "Required Workflow", step by step, through the HTTP API only.
mod common;

use axum::http::StatusCode;
use common::TestApp;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Email/password, then the code from the development email log, then a JWT.
async fn login(app: &TestApp, email: &str, password: &str) -> String {
    let body = json!({ "email": email, "password": password });
    let (status, challenge) = app.send("POST", "/auth/login", None, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{challenge}");
    assert!(challenge["login_challenge_id"].is_string());
    assert!(challenge.get("access_token").is_none());

    let path = format!("/dev/email-logs/latest?email={email}");
    let (status, mail) = app.send("GET", &path, None, None).await;
    assert_eq!(status, StatusCode::OK, "{mail}");

    let body = json!({
        "login_challenge_id": challenge["login_challenge_id"],
        "code": mail["code"],
    });
    let (status, session) = app.send("POST", "/auth/verify-2fa", None, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{session}");
    session["access_token"].as_str().unwrap().to_string()
}

#[sqlx::test]
async fn required_workflow(db: PgPool) {
    let app = TestApp::new(db).await;
    let config = app.state.config.clone();

    // 1. Create Admin and James Bond.
    let (status, _) = app.send("POST", "/seed/users", None, None).await;
    assert_eq!(status, StatusCode::OK);

    // 2-4. Admin logs in with 2FA.
    let admin = login(&app, &config.seed_admin_email, &config.seed_admin_password).await;

    // 5. Admin creates exactly 5 tasks.
    let mut ids: Vec<Value> = Vec::new();
    for (n, priority) in ["high", "medium", "low", "medium", "low"]
        .iter()
        .enumerate()
    {
        let body = json!({ "title": format!("Task {}", n + 1), "priority": priority });
        let (status, task) = app.send("POST", "/tasks", Some(&admin), Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{task}");
        ids.push(task["id"].clone());
    }

    // 6. Admin assigns exactly 3 of them to James Bond.
    let body = json!({ "task_ids": &ids[..3], "assignee_email": config.seed_staff_email });
    let (status, assigned) = app
        .send("POST", "/tasks/assign", Some(&admin), Some(body))
        .await;
    assert_eq!(status, StatusCode::OK, "{assigned}");
    assert_eq!(assigned["assigned_count"], 3);

    // 7-8. James Bond logs in with 2FA.
    let bond = login(&app, &config.seed_staff_email, &config.seed_staff_password).await;

    // 9. James Bond cannot create a task.
    let body = json!({ "title": "Not allowed" });
    let (status, _) = app.send("POST", "/tasks", Some(&bond), Some(body)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 10. He sees exactly his 3 tasks, loaded from the database.
    let (status, first) = app
        .send("GET", "/tasks/view-my-tasks", Some(&bond), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(
        first["user"],
        json!({ "email": config.seed_staff_email, "role": "staff" })
    );
    assert_eq!(first["summary"]["total_assigned_tasks"], 3);
    assert_eq!(first["cache"]["hit"], false);
    let seen: Vec<Value> = first["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].clone())
        .collect();
    assert_eq!(seen.len(), 3);
    assert!(ids[..3].iter().all(|id| seen.contains(id)));

    // 11. The same request again is served from the cache.
    let (_, second) = app
        .send("GET", "/tasks/view-my-tasks", Some(&bond), None)
        .await;
    assert_eq!(second["cache"]["hit"], true);
    assert_eq!(second["tasks"], first["tasks"]);
}
