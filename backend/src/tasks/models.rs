use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Default, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Todo,
    InProgress,
    Done,
}

#[derive(Default, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum TaskPriority {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateTask {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub status: TaskStatus,
    #[serde(default)]
    pub priority: TaskPriority,
}

#[derive(Deserialize, ToSchema)]
pub struct AssignTasks {
    /// A set, so an id repeated in the request counts once.
    pub task_ids: HashSet<Uuid>,
    pub assignee_email: String,
}

#[derive(Serialize, FromRow, ToSchema)]
pub struct Task {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub created_by_id: Uuid,
    pub assigned_to_id: Option<Uuid>,
    pub assigned_to: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct TaskList {
    pub tasks: Vec<Task>,
}

#[derive(Serialize, ToSchema)]
pub struct AssignedTasks {
    pub assigned_count: usize,
    pub tasks: Vec<Task>,
}

/// The part of the view-my-tasks response that is cached in Redis.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct MyTasks {
    pub user: TaskUser,
    pub tasks: Vec<MyTask>,
    pub summary: Summary,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct TaskUser {
    pub email: String,
    pub role: String,
}

#[derive(Serialize, Deserialize, FromRow, ToSchema)]
pub struct MyTask {
    pub id: Uuid,
    pub title: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub assigned_to: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct Summary {
    pub total_assigned_tasks: usize,
}

#[derive(Serialize, ToSchema)]
pub struct MyTasksResponse {
    #[serde(flatten)]
    pub my_tasks: MyTasks,
    pub cache: CacheInfo,
}

#[derive(Serialize, ToSchema)]
pub struct CacheInfo {
    pub hit: bool,
}
