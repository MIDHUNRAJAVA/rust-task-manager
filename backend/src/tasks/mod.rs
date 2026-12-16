mod models;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use redis::AsyncCommands;
use utoipa::OpenApi;
use uuid::Uuid;

use crate::{
    error::{AppError, AppJson, AppResult},
    jwt::AuthUser,
    state::AppState,
};
use models::*;

const MAX_TITLE_LENGTH: usize = 200;

#[derive(OpenApi)]
#[openapi(paths(list_tasks, create_task, assign_tasks, view_my_tasks))]
pub struct TasksApi;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/tasks", get(list_tasks).post(create_task))
        .route("/tasks/assign", post(assign_tasks))
        .route("/tasks/view-my-tasks", get(view_my_tasks))
}

/// List all tasks (admin)
#[utoipa::path(get, path = "/tasks", tag = "Tasks", security(("bearer" = [])), responses(
    (status = 200, description = "All tasks, oldest first", body = TaskList),
    (status = 401, description = "Missing or invalid token"),
    (status = 403, description = "Admin only"),
))]
async fn list_tasks(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<TaskList>> {
    user.require_admin()?;
    let tasks = sqlx::query_as(
        "SELECT t.*, u.email AS assigned_to
         FROM tasks t LEFT JOIN users u ON u.id = t.assigned_to_id
         ORDER BY t.created_at, t.id",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(TaskList { tasks }))
}

// Admin handlers take the body as a `Result` so that the role check runs before a bad body
// is rejected: staff always get 403.

/// Create a task (admin)
#[utoipa::path(post, path = "/tasks", tag = "Tasks", request_body = CreateTask, security(("bearer" = [])), responses(
    (status = 201, description = "Task created", body = Task),
    (status = 400, description = "Blank or too long title, or invalid value"),
    (status = 401, description = "Missing or invalid token"),
    (status = 403, description = "Admin only"),
))]
async fn create_task(
    State(state): State<AppState>,
    user: AuthUser,
    body: AppResult<AppJson<CreateTask>>,
) -> AppResult<(StatusCode, Json<Task>)> {
    user.require_admin()?;
    let AppJson(input) = body?;
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("title must not be blank".into()));
    }
    if title.chars().count() > MAX_TITLE_LENGTH {
        return Err(AppError::BadRequest(format!(
            "title must be at most {MAX_TITLE_LENGTH} characters"
        )));
    }

    let task = sqlx::query_as(
        "INSERT INTO tasks (title, description, status, priority, created_by_id)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING *, NULL AS assigned_to",
    )
    .bind(title)
    .bind(input.description)
    .bind(input.status)
    .bind(input.priority)
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    Ok((StatusCode::CREATED, Json(task)))
}

/// Assign tasks to a user (admin)
#[utoipa::path(post, path = "/tasks/assign", tag = "Tasks", request_body = AssignTasks, security(("bearer" = [])), responses(
    (status = 200, description = "Tasks assigned", body = AssignedTasks),
    (status = 400, description = "No task ids"),
    (status = 401, description = "Missing or invalid token"),
    (status = 403, description = "Admin only"),
    (status = 404, description = "Unknown task or user; nothing is changed"),
))]
async fn assign_tasks(
    State(state): State<AppState>,
    user: AuthUser,
    body: AppResult<AppJson<AssignTasks>>,
) -> AppResult<Json<AssignedTasks>> {
    user.require_admin()?;
    let AppJson(input) = body?;
    if input.task_ids.is_empty() {
        return Err(AppError::BadRequest("task_ids must not be empty".into()));
    }
    let task_ids = Vec::from_iter(input.task_ids);
    let assignee_email = input.assignee_email.trim().to_lowercase();

    let assignee_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&assignee_email)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::NotFound("assignee not found".into()))?;

    // An early return drops the transaction, which rolls it back.
    let mut tx = state.db.begin().await?;

    // Lock the rows so the previous assignees cannot change before the update. Locking in id
    // order prevents deadlocks between overlapping requests.
    let previous_assignees: Vec<Option<Uuid>> = sqlx::query_scalar(
        "SELECT assigned_to_id FROM tasks WHERE id = ANY($1) ORDER BY id FOR UPDATE",
    )
    .bind(&task_ids)
    .fetch_all(&mut *tx)
    .await?;
    if previous_assignees.len() != task_ids.len() {
        return Err(AppError::NotFound("one or more tasks not found".into()));
    }

    let tasks: Vec<Task> = sqlx::query_as(
        "WITH updated AS (
             UPDATE tasks SET assigned_to_id = $1, updated_at = now()
             WHERE id = ANY($2)
             RETURNING *, $3 AS assigned_to
         )
         SELECT * FROM updated ORDER BY created_at, id",
    )
    .bind(assignee_id)
    .bind(&task_ids)
    .bind(&assignee_email)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let affected_users = previous_assignees
        .into_iter()
        .flatten()
        .chain([assignee_id]);
    let keys: Vec<String> = affected_users.map(cache_key).collect();
    // The assignment is already committed, so do not fail the request. The TTL bounds staleness.
    if let Err(error) = state.redis.clone().del::<_, ()>(&keys).await {
        tracing::error!(%error, ?keys, "cache invalidation failed");
    }

    Ok(Json(AssignedTasks {
        assigned_count: tasks.len(),
        tasks,
    }))
}

/// The caller's own tasks, with cache metadata
#[utoipa::path(get, path = "/tasks/view-my-tasks", tag = "Tasks", security(("bearer" = [])), responses(
    (status = 200, description = "cache.hit is false on the first call, then true", body = MyTasksResponse),
    (status = 401, description = "Missing or invalid token"),
))]
async fn view_my_tasks(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<MyTasksResponse>> {
    if let Some(my_tasks) = read_cache(&state, user.id).await {
        return Ok(Json(MyTasksResponse {
            my_tasks,
            cache: CacheInfo { hit: true },
        }));
    }

    let user_id = user.id;
    let tasks: Vec<MyTask> = sqlx::query_as(
        "SELECT t.id, t.title, t.status, t.priority, u.email AS assigned_to
         FROM tasks t JOIN users u ON u.id = t.assigned_to_id
         WHERE t.assigned_to_id = $1
         ORDER BY t.created_at, t.id",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;
    let my_tasks = MyTasks {
        user: TaskUser {
            email: user.email,
            role: user.role,
        },
        summary: Summary {
            total_assigned_tasks: tasks.len(),
        },
        tasks,
    };
    write_cache(&state, user_id, &my_tasks).await;

    Ok(Json(MyTasksResponse {
        my_tasks,
        cache: CacheInfo { hit: false },
    }))
}

fn cache_key(user_id: Uuid) -> String {
    format!("tasks:view-my-tasks:{user_id}")
}

/// Returns `None` on a miss, and also when Redis fails so the caller falls back to the database.
async fn read_cache(state: &AppState, user_id: Uuid) -> Option<MyTasks> {
    let cached: Option<String> = state
        .redis
        .clone()
        .get(cache_key(user_id))
        .await
        .inspect_err(|error| tracing::warn!(%error, "cache read failed"))
        .ok()?;
    serde_json::from_str(&cached?)
        .inspect_err(|error| tracing::warn!(%error, "cached value is invalid"))
        .ok()
}

async fn write_cache(state: &AppState, user_id: Uuid, my_tasks: &MyTasks) {
    let json = serde_json::to_string(my_tasks).expect("MyTasks always serializes");
    let ttl = state.config.cache_ttl_seconds;
    let result: redis::RedisResult<()> = state
        .redis
        .clone()
        .set_ex(cache_key(user_id), json, ttl)
        .await;
    if let Err(error) = result {
        tracing::warn!(%error, "cache write failed");
    }
}
