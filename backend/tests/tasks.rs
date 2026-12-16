mod common;

use axum::http::StatusCode;
use common::TestApp;
use redis::AsyncCommands;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const STAFF_EMAIL: &str = "staff@example.com";

/// Creates `count` tasks titled "Task 1", "Task 2", ... and returns their ids.
async fn create_tasks(app: &TestApp, admin: &str, count: usize) -> Vec<Value> {
    let mut ids = Vec::new();
    for n in 1..=count {
        let body = json!({ "title": format!("Task {n}"), "priority": "high" });
        let (status, task) = app.send("POST", "/tasks", Some(admin), Some(body)).await;
        assert_eq!(status, StatusCode::CREATED);
        ids.push(task["id"].clone());
    }
    ids
}

async fn assign(app: &TestApp, token: &str, ids: &[Value], email: &str) -> (StatusCode, Value) {
    let body = json!({ "task_ids": ids, "assignee_email": email });
    app.send("POST", "/tasks/assign", Some(token), Some(body))
        .await
}

async fn view(app: &TestApp, token: &str) -> Value {
    let (status, body) = app
        .send("GET", "/tasks/view-my-tasks", Some(token), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    body
}

#[sqlx::test]
async fn staff_sees_exactly_the_three_assigned_tasks(db: PgPool) {
    let app = TestApp::new(db).await;
    let (admin_id, admin) = app.user_with_token("admin@example.com", "admin").await;
    let (staff_id, staff) = app.user_with_token(STAFF_EMAIL, "staff").await;

    let ids = create_tasks(&app, &admin, 5).await;
    // The repeated id must not be counted twice.
    let request = [&ids[..3], &ids[..1]].concat();
    let (status, assigned) = assign(&app, &admin, &request, STAFF_EMAIL).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(assigned["assigned_count"], 3);
    assert_eq!(assigned["tasks"].as_array().unwrap().len(), 3);
    let task = &assigned["tasks"][0];
    assert_eq!(task["created_by_id"], json!(admin_id));
    assert_eq!(task["assigned_to_id"], json!(staff_id));
    assert_eq!(task["assigned_to"], STAFF_EMAIL);

    let task = |n: usize| {
        json!({
            "id": ids[n - 1],
            "title": format!("Task {n}"),
            "status": "todo",
            "priority": "high",
            "assigned_to": STAFF_EMAIL,
        })
    };
    let expected = json!({
        "user": { "email": STAFF_EMAIL, "role": "staff" },
        "tasks": [task(1), task(2), task(3)],
        "summary": { "total_assigned_tasks": 3 },
        "cache": { "hit": false },
    });
    assert_eq!(view(&app, &staff).await, expected);
    assert_eq!(view(&app, &admin).await["tasks"], json!([]));
}

#[sqlx::test]
async fn create_returns_the_full_task_with_defaults(db: PgPool) {
    let app = TestApp::new(db).await;
    let (admin_id, admin) = app.user_with_token("admin@example.com", "admin").await;

    let body = json!({ "title": "  Write docs " });
    let (status, mut task) = app.send("POST", "/tasks", Some(&admin), Some(body)).await;
    assert_eq!(status, StatusCode::CREATED);
    let fields = task.as_object_mut().unwrap();
    for generated in ["id", "created_at", "updated_at"] {
        assert!(fields.remove(generated).unwrap().is_string());
    }
    let expected = json!({
        "title": "Write docs",
        "description": "",
        "status": "todo",
        "priority": "medium",
        "created_by_id": admin_id,
        "assigned_to_id": null,
        "assigned_to": null,
    });
    assert_eq!(task, expected);
}

#[sqlx::test]
async fn staff_gets_403_even_with_an_invalid_body(db: PgPool) {
    let app = TestApp::new(db).await;
    let (_, staff) = app.user_with_token(STAFF_EMAIL, "staff").await;

    for path in ["/tasks", "/tasks/assign"] {
        for body in [Some(json!({ "title": "Valid" })), Some(json!([])), None] {
            let (status, response) = app.send("POST", path, Some(&staff), body).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
            assert!(response["error"].is_string());
        }
    }
    let (status, _) = assign(&app, &staff, &[json!(Uuid::new_v4())], STAFF_EMAIL).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn admin_lists_all_tasks_and_staff_cannot(db: PgPool) {
    let app = TestApp::new(db).await;
    let (_, admin) = app.user_with_token("admin@example.com", "admin").await;
    let (_, staff) = app.user_with_token(STAFF_EMAIL, "staff").await;
    let ids = create_tasks(&app, &admin, 2).await;
    assign(&app, &admin, &ids[..1], STAFF_EMAIL).await;

    let (status, body) = app.send("GET", "/tasks", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["tasks"].as_array().unwrap().len(), 2);
    assert_eq!(body["tasks"][0]["id"], ids[0]);
    assert_eq!(body["tasks"][0]["assigned_to"], STAFF_EMAIL);
    assert_eq!(body["tasks"][1]["assigned_to"], Value::Null);

    let (status, _) = app.send("GET", "/tasks", Some(&staff), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn missing_token_gets_401(db: PgPool) {
    let app = TestApp::new(db).await;
    for (method, path) in [
        ("GET", "/tasks"),
        ("POST", "/tasks"),
        ("POST", "/tasks/assign"),
        ("GET", "/tasks/view-my-tasks"),
    ] {
        let (status, _) = app.send(method, path, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[sqlx::test]
async fn invalid_input_gets_400(db: PgPool) {
    let app = TestApp::new(db).await;
    let (_, admin) = app.user_with_token("admin@example.com", "admin").await;

    for (path, body) in [
        ("/tasks", json!({})),
        ("/tasks", json!({ "title": "  " })),
        ("/tasks", json!({ "title": "x".repeat(201) })),
        ("/tasks", json!({ "title": "null \0 character" })),
        ("/tasks", json!({ "title": "A", "status": "unknown" })),
        ("/tasks", json!({ "title": "A", "priority": "urgent" })),
        (
            "/tasks/assign",
            json!({ "task_ids": [], "assignee_email": STAFF_EMAIL }),
        ),
        (
            "/tasks/assign",
            json!({ "task_ids": ["not-a-uuid"], "assignee_email": STAFF_EMAIL }),
        ),
    ] {
        let (status, response) = app
            .send("POST", path, Some(&admin), Some(body.clone()))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path} {body}");
        assert!(response["error"].is_string());
    }
}

#[sqlx::test]
async fn assigning_an_unknown_task_or_user_changes_nothing(db: PgPool) {
    let app = TestApp::new(db).await;
    let (_, admin) = app.user_with_token("admin@example.com", "admin").await;
    let (_, staff) = app.user_with_token(STAFF_EMAIL, "staff").await;
    let mut ids = create_tasks(&app, &admin, 1).await;

    let (status, _) = assign(&app, &admin, &ids, "nobody@example.com").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    ids.push(json!(Uuid::new_v4()));
    let (status, _) = assign(&app, &admin, &ids, STAFF_EMAIL).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    assert_eq!(view(&app, &staff).await["tasks"], json!([]));
}

#[sqlx::test]
async fn view_is_cached_with_a_ttl(db: PgPool) {
    let app = TestApp::new(db).await;
    let (staff_id, staff) = app.user_with_token(STAFF_EMAIL, "staff").await;

    let mut first = view(&app, &staff).await;
    assert_eq!(first["cache"]["hit"], false);
    first["cache"]["hit"] = json!(true);
    assert_eq!(view(&app, &staff).await, first);

    let key = format!("tasks:view-my-tasks:{staff_id}");
    let ttl: i64 = app.state.redis.clone().ttl(key).await.unwrap();
    assert!((1..=app.state.config.cache_ttl_seconds as i64).contains(&ttl));
}

#[sqlx::test]
async fn assigning_invalidates_the_new_and_previous_assignee(db: PgPool) {
    let app = TestApp::new(db).await;
    let (_, admin) = app.user_with_token("admin@example.com", "admin").await;
    let (_, first) = app.user_with_token("first@example.com", "staff").await;
    let (_, second) = app.user_with_token("second@example.com", "staff").await;
    let ids = create_tasks(&app, &admin, 1).await;

    // Each round starts with both views cached.
    for (email, first_total, second_total) in
        [("first@example.com", 1, 0), ("second@example.com", 0, 1)]
    {
        view(&app, &first).await;
        view(&app, &second).await;
        assert_eq!(view(&app, &first).await["cache"]["hit"], true);
        assert_eq!(view(&app, &second).await["cache"]["hit"], true);

        let (status, _) = assign(&app, &admin, &ids, email).await;
        assert_eq!(status, StatusCode::OK);

        for (token, total) in [(&first, first_total), (&second, second_total)] {
            let body = view(&app, token).await;
            assert_eq!(body["summary"]["total_assigned_tasks"], total);
        }
    }
}

#[sqlx::test]
async fn redis_failure_falls_back_to_the_database(db: PgPool) {
    let mut app = TestApp::new(db).await;
    let (_, admin) = app.user_with_token("admin@example.com", "admin").await;
    let (_, staff) = app.user_with_token(STAFF_EMAIL, "staff").await;

    // Nothing listens on port 1.
    app.state.redis = redis::Client::open("redis://127.0.0.1:1")
        .unwrap()
        .get_connection_manager_lazy(
            redis::aio::ConnectionManagerConfig::new().set_number_of_retries(0),
        )
        .unwrap();
    app.router = task_manager::build_app(app.state.clone());

    let ids = create_tasks(&app, &admin, 1).await;
    let (status, _) = assign(&app, &admin, &ids, STAFF_EMAIL).await;
    assert_eq!(status, StatusCode::OK);
    for _ in 0..2 {
        let body = view(&app, &staff).await;
        assert_eq!(body["summary"]["total_assigned_tasks"], 1);
        assert_eq!(body["cache"]["hit"], false);
    }
}
