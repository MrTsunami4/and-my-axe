use askama::Template;
use askama_web::WebTemplate;
use axum::{
    Form,
    extract::{FromRequestParts, Path, State},
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::Cookie;
use sqlx::SqlitePool;
use tracing::{error, info};

use crate::db;
use crate::models::{CreateTask, LoginForm, RegisterForm, Task};

// Extractor for authenticated user
pub struct AuthenticatedUser(pub String);

impl<S> FromRequestParts<S> for AuthenticatedUser
where
    SqlitePool: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let pool = SqlitePool::from_ref(state);
        let cookies = CookieJar::from_request_parts(parts, state)
            .await
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Cookie error").into_response())?;

        if let Some(session_cookie) = cookies.get("session_id") {
            let session_id = session_cookie.value();
            if let Ok(Some(user_id)) = db::get_user_id_from_session(&pool, session_id).await {
                return Ok(Self(user_id));
            }
        }

        Err(Redirect::to("/login").into_response())
    }
}

// Helper trait to extract SqlitePool from state
pub trait FromRef<T> {
    fn from_ref(input: &T) -> Self;
}

impl FromRef<Self> for SqlitePool {
    fn from_ref(input: &Self) -> Self {
        input.clone()
    }
}

#[derive(Template, WebTemplate)]
#[template(path = "index.html")]
pub struct IndexTemplate {
    pub tasks: Vec<Task>,
    pub username: String,
}

#[derive(Template, WebTemplate)]
#[template(path = "task_item.html")]
pub struct TaskItemTemplate {
    pub task: Task,
}

#[derive(Template, WebTemplate)]
#[template(path = "login.html")]
pub struct LoginTemplate {
    pub error: Option<String>,
}

#[derive(Template, WebTemplate)]
#[template(path = "register.html")]
pub struct RegisterTemplate {
    pub error: Option<String>,
}

pub async fn render_index(
    State(pool): State<SqlitePool>,
    AuthenticatedUser(user_id): AuthenticatedUser,
) -> impl IntoResponse {
    info!("render_index called for user {}", user_id);

    // Get username for display
    let username = sqlx::query_scalar("SELECT username FROM users WHERE id = ?")
        .bind(&user_id)
        .fetch_one(&pool)
        .await
        .unwrap_or_else(|_| "User".to_string());

    match db::get_tasks_for_user(&pool, &user_id, true).await {
        Ok(tasks) => IndexTemplate { tasks, username }.into_response(),
        Err(e) => {
            error!("Failed to fetch tasks for user {}: {}", user_id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to load tasks").into_response()
        }
    }
}

pub async fn web_create_task(
    State(pool): State<SqlitePool>,
    AuthenticatedUser(user_id): AuthenticatedUser,
    Form(payload): Form<CreateTask>,
) -> impl IntoResponse {
    info!("web_create_task called by user {}", user_id);

    match db::create_task(&pool, &user_id, payload).await {
        Ok(task) => TaskItemTemplate { task }.into_response(),
        Err(e) => {
            error!("Failed to create task for user {}: {}", user_id, e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to create task").into_response()
        }
    }
}

pub async fn web_toggle_task(
    State(pool): State<SqlitePool>,
    AuthenticatedUser(user_id): AuthenticatedUser,
    Path(id): Path<String>,
) -> impl IntoResponse {
    info!("web_toggle_task called for id = {} by user {}", id, user_id);

    match db::toggle_task_completion(&pool, &id, &user_id).await {
        Ok(task) => TaskItemTemplate { task }.into_response(),
        Err(e) => {
            error!("Failed to toggle task {}: {}", id, e);
            match e {
                sqlx::Error::RowNotFound => {
                    (StatusCode::NOT_FOUND, "Task not found or not authorized").into_response()
                }
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "Database error").into_response(),
            }
        }
    }
}

pub async fn web_delete_task(
    State(pool): State<SqlitePool>,
    AuthenticatedUser(user_id): AuthenticatedUser,
    Path(id): Path<String>,
) -> impl IntoResponse {
    info!("web_delete_task called for id = {} by user {}", id, user_id);
    let rows_affected = match db::delete_task(&pool, &id, &user_id).await {
        Ok(rows) => rows,
        Err(e) => {
            error!("Failed to delete task {}: {}", id, e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete task").into_response();
        }
    };

    if rows_affected == 0 {
        return (StatusCode::NOT_FOUND, "Task not found or not authorized").into_response();
    }

    StatusCode::OK.into_response()
}

// Auth controllers
pub async fn render_login() -> impl IntoResponse {
    LoginTemplate { error: None }.into_response()
}

pub async fn web_login(
    State(pool): State<SqlitePool>,
    jar: CookieJar,
    Form(payload): Form<LoginForm>,
) -> impl IntoResponse {
    match db::verify_user(&pool, &payload.username, &payload.password).await {
        Ok(Some(user)) => match db::create_session(&pool, &user.id).await {
            Ok(session_id) => {
                let mut cookie = Cookie::new("session_id", session_id);
                cookie.set_path("/");
                cookie.set_http_only(true);
                cookie.set_same_site(axum_extra::extract::cookie::SameSite::Lax);

                (jar.add(cookie), Redirect::to("/")).into_response()
            }
            Err(e) => {
                error!("Session creation failed: {}", e);
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error").into_response()
            }
        },
        Ok(None) => LoginTemplate {
            error: Some("Invalid username or password".to_string()),
        }
        .into_response(),
        Err(e) => {
            error!("Login error: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error").into_response()
        }
    }
}

pub async fn render_register() -> impl IntoResponse {
    RegisterTemplate { error: None }.into_response()
}

pub async fn web_register(
    State(pool): State<SqlitePool>,
    jar: CookieJar,
    Form(payload): Form<RegisterForm>,
) -> impl IntoResponse {
    match db::register_user(&pool, &payload.username, &payload.password).await {
        Ok(user) => match db::create_session(&pool, &user.id).await {
            Ok(session_id) => {
                let mut cookie = Cookie::new("session_id", session_id);
                cookie.set_path("/");
                cookie.set_http_only(true);
                cookie.set_same_site(axum_extra::extract::cookie::SameSite::Lax);

                (jar.add(cookie), Redirect::to("/")).into_response()
            }
            Err(e) => {
                error!("Session creation failed after registration: {}", e);
                Redirect::to("/login").into_response()
            }
        },
        Err(e) => {
            error!("Registration error: {}", e);
            RegisterTemplate {
                error: Some("Username already exists or other error".to_string()),
            }
            .into_response()
        }
    }
}

pub async fn web_logout(State(pool): State<SqlitePool>, jar: CookieJar) -> impl IntoResponse {
    if let Some(session_cookie) = jar.get("session_id") {
        let _ = db::delete_session(&pool, session_cookie.value()).await;
    }

    (jar.remove("session_id"), Redirect::to("/login")).into_response()
}
