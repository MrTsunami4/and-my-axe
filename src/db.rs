use crate::models::{CreateTask, Task};
use chrono::Utc;
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
use tracing::{debug, info};
use uuid::Uuid;

pub async fn init_db() -> Result<SqlitePool, sqlx::Error> {
    debug!("Connecting to SQLite database at sqlite:tasks.db");
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect("sqlite:tasks.db?mode=rwc")
        .await?;

    info!("Connected to database, creating tables if needed");
    sqlx::query(
        r"
        CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY NOT NULL,
            title TEXT NOT NULL,
            description TEXT,
            completed INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        )
        ",
    )
    .execute(&pool)
    .await?;

    debug!("Database initialization complete");
    Ok(pool)
}

pub async fn get_tasks(pool: &SqlitePool, order_by_desc: bool) -> Result<Vec<Task>, sqlx::Error> {
    let query = if order_by_desc {
        "SELECT id, title, description, completed, created_at, updated_at FROM tasks ORDER BY created_at DESC"
    } else {
        "SELECT id, title, description, completed, created_at, updated_at FROM tasks"
    };

    sqlx::query_as(query).fetch_all(pool).await
}

pub async fn create_task(pool: &SqlitePool, payload: CreateTask) -> Result<Task, sqlx::Error> {
    let now = Utc::now();
    let id = Uuid::now_v7().to_string();

    sqlx::query_as(
        r"
        INSERT INTO tasks (id, title, description, completed, created_at, updated_at)
        VALUES (?, ?, ?, 0, ?, ?)
        RETURNING id, title, description, completed, created_at, updated_at
        ",
    )
    .bind(&id)
    .bind(&payload.title)
    .bind(&payload.description)
    .bind(now.to_rfc3339())
    .bind(now.to_rfc3339())
    .fetch_one(pool)
    .await
}

pub async fn toggle_task_completion(pool: &SqlitePool, id: &str) -> Result<Task, sqlx::Error> {
    let now = Utc::now();
    sqlx::query_as(
        r"
        UPDATE tasks
        SET completed = NOT completed, updated_at = ?
        WHERE id = ?
        RETURNING id, title, description, completed, created_at, updated_at
        ",
    )
    .bind(now.to_rfc3339())
    .bind(id)
    .fetch_one(pool)
    .await
}

pub async fn delete_task(pool: &SqlitePool, id: &str) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM tasks WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;

    Ok(result.rows_affected())
}
