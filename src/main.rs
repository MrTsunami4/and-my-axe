mod db;
mod models;
mod routes;
mod web_controllers;

use routes::create_routes;
use tracing::{error, info};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    info!("Starting application");

    let pool = db::init_db().await.expect("Failed to initialize database");
    info!("Database initialized successfully");

    let app = create_routes(pool);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("Failed to bind to address");

    info!("Server running on http://127.0.0.1:3000");

    if let Err(e) = axum::serve(listener, app).await {
        error!("Server error: {}", e);
        panic!("Failed to start server: {e}");
    }
}
