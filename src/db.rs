use crate::models::{CreateTask, Task, User};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use chrono::{Duration, Utc};
use rand::rngs::OsRng;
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

    // Create users table
    sqlx::query(
        r"
        CREATE TABLE IF NOT EXISTS users (
            id TEXT PRIMARY KEY NOT NULL,
            username TEXT UNIQUE NOT NULL,
            password_hash TEXT NOT NULL,
            created_at TEXT NOT NULL
        )
        ",
    )
    .execute(&pool)
    .await?;

    // Create tasks table with user_id
    sqlx::query(
        r"
        CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY NOT NULL,
            user_id TEXT NOT NULL,
            title TEXT NOT NULL,
            description TEXT,
            completed INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (user_id) REFERENCES users (id)
        )
        ",
    )
    .execute(&pool)
    .await?;

    // Create sessions table
    sqlx::query(
        r"
        CREATE TABLE IF NOT EXISTS sessions (
            id TEXT PRIMARY KEY NOT NULL,
            user_id TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            FOREIGN KEY (user_id) REFERENCES users (id)
        )
        ",
    )
    .execute(&pool)
    .await?;

    debug!("Database initialization complete");
    Ok(pool)
}

pub async fn get_tasks_for_user(
    pool: &SqlitePool,
    user_id: &str,
    order_by_desc: bool,
) -> Result<Vec<Task>, sqlx::Error> {
    let query = if order_by_desc {
        "SELECT id, user_id, title, description, completed, created_at, updated_at FROM tasks WHERE user_id = ? ORDER BY created_at DESC"
    } else {
        "SELECT id, user_id, title, description, completed, created_at, updated_at FROM tasks WHERE user_id = ?"
    };

    sqlx::query_as(query).bind(user_id).fetch_all(pool).await
}

pub async fn create_task(
    pool: &SqlitePool,
    user_id: &str,
    payload: CreateTask,
) -> Result<Task, sqlx::Error> {
    let now = Utc::now();
    let id = Uuid::now_v7().to_string();

    sqlx::query_as(
        r"
        INSERT INTO tasks (id, user_id, title, description, completed, created_at, updated_at)
        VALUES (?, ?, ?, ?, 0, ?, ?)
        RETURNING id, user_id, title, description, completed, created_at, updated_at
        ",
    )
    .bind(&id)
    .bind(user_id)
    .bind(&payload.title)
    .bind(&payload.description)
    .bind(now.to_rfc3339())
    .bind(now.to_rfc3339())
    .fetch_one(pool)
    .await
}

pub async fn toggle_task_completion(
    pool: &SqlitePool,
    id: &str,
    user_id: &str,
) -> Result<Task, sqlx::Error> {
    let now = Utc::now();
    sqlx::query_as(
        r"
        UPDATE tasks
        SET completed = NOT completed, updated_at = ?
        WHERE id = ? AND user_id = ?
        RETURNING id, user_id, title, description, completed, created_at, updated_at
        ",
    )
    .bind(now.to_rfc3339())
    .bind(id)
    .bind(user_id)
    .fetch_one(pool)
    .await
}

pub async fn delete_task(pool: &SqlitePool, id: &str, user_id: &str) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM tasks WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .execute(pool)
        .await?;

    Ok(result.rows_affected())
}

// User operations
pub async fn register_user(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> Result<User, sqlx::Error> {
    let id = Uuid::now_v7().to_string();
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let password_hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| sqlx::Error::Protocol(format!("Hashing error: {e}")))?
        .to_string();

    let now = Utc::now();
    sqlx::query_as(
        r"
        INSERT INTO users (id, username, password_hash, created_at)
        VALUES (?, ?, ?, ?)
        RETURNING id, username, password_hash
        ",
    )
    .bind(&id)
    .bind(username)
    .bind(&password_hash)
    .bind(now.to_rfc3339())
    .fetch_one(pool)
    .await
}

pub async fn verify_user(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> Result<Option<User>, sqlx::Error> {
    let user: Option<User> =
        sqlx::query_as("SELECT id, username, password_hash FROM users WHERE username = ?")
            .bind(username)
            .fetch_optional(pool)
            .await?;

    if let Some(user) = user {
        let parsed_hash = PasswordHash::new(&user.password_hash)
            .map_err(|e| sqlx::Error::Protocol(format!("Hash parsing error: {e}")))?;

        if Argon2::default()
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok()
        {
            return Ok(Some(user));
        }
    }

    Ok(None)
}

// Session operations
pub async fn create_session(pool: &SqlitePool, user_id: &str) -> Result<String, sqlx::Error> {
    let id = Uuid::now_v7().to_string();
    let expires_at = Utc::now() + Duration::days(7);

    sqlx::query("INSERT INTO sessions (id, user_id, expires_at) VALUES (?, ?, ?)")
        .bind(&id)
        .bind(user_id)
        .bind(expires_at.to_rfc3339())
        .execute(pool)
        .await?;

    Ok(id)
}

pub async fn get_user_id_from_session(
    pool: &SqlitePool,
    session_id: &str,
) -> Result<Option<String>, sqlx::Error> {
    let session: Option<(String,)> =
        sqlx::query_as("SELECT user_id FROM sessions WHERE id = ? AND expires_at > ?")
            .bind(session_id)
            .bind(Utc::now().to_rfc3339())
            .fetch_optional(pool)
            .await?;

    Ok(session.map(|s| s.0))
}

pub async fn delete_session(pool: &SqlitePool, session_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE id = ?")
        .bind(session_id)
        .execute(pool)
        .await?;

    Ok(())
}
