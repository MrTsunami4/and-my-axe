use axum::{
    Router,
    routing::{delete, get, post, put},
};
use sqlx::SqlitePool;
use tracing::debug;

use crate::web_controllers::{render_index, web_create_task, web_delete_task, web_toggle_task};

pub fn create_routes(pool: SqlitePool) -> Router {
    debug!("Setting up routes");
    Router::new()
        .route("/", get(render_index))
        .route("/web/tasks", post(web_create_task))
        .route("/web/tasks/{id}/toggle", put(web_toggle_task))
        .route("/web/tasks/{id}", delete(web_delete_task))
        .with_state(pool)
}
