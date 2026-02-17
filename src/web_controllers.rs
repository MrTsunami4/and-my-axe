use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use sqlx::SqlitePool;
use tracing::{error, info};

use crate::db;
use crate::models::{CreateTask, Task};

#[derive(Template, WebTemplate)]
#[template(path = "index.html")]
pub struct IndexTemplate {
    pub tasks: Vec<Task>,
}

#[derive(Template, WebTemplate)]
#[template(path = "task_item.html")]
pub struct TaskItemTemplate {
    pub task: Task,
}

pub async fn render_index(State(pool): State<SqlitePool>) -> impl IntoResponse {
    info!("render_index called");
    match db::get_tasks(&pool, true).await {
        Ok(tasks) => IndexTemplate { tasks }.into_response(),
        Err(e) => {
            error!("Failed to fetch all tasks: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to load tasks").into_response()
        }
    }
}

pub async fn web_create_task(
    State(pool): State<SqlitePool>,
    Form(payload): Form<CreateTask>,
) -> impl IntoResponse {
    info!("web_create_task called");

    match db::create_task(&pool, payload).await {
        Ok(task) => TaskItemTemplate { task }.into_response(),
        Err(e) => {
            error!("Failed to create task: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to create task").into_response()
        }
    }
}

pub async fn web_toggle_task(
    State(pool): State<SqlitePool>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    info!("web_toggle_task called for id = {}", id);

    match db::toggle_task_completion(&pool, &id).await {
        Ok(task) => TaskItemTemplate { task }.into_response(),
        Err(e) => {
            error!("Failed to toggle task {}: {}", id, e);
            match e {
                sqlx::Error::RowNotFound => {
                    (StatusCode::NOT_FOUND, "Task not found").into_response()
                }
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "Database error").into_response(),
            }
        }
    }
}

pub async fn web_delete_task(
    State(pool): State<SqlitePool>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    info!("web_delete_task called for id = {}", id);
    let rows_affected = match db::delete_task(&pool, &id).await {
        Ok(rows) => rows,
        Err(e) => {
            error!("Failed to delete task {}: {}", id, e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete task").into_response();
        }
    };

    if rows_affected == 0 {
        return (StatusCode::NOT_FOUND, "Task not found").into_response();
    }

    StatusCode::OK.into_response()
}
