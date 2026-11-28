use axum::{routing::get, Json, Router};
use serde::Serialize;
use axum::{extract::State, http::StatusCode};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};
use tokio::signal;
use tower_http::trace::TraceLayer;
use tracing::info;

#[derive(Clone)]
struct AppState {
    ready: Arc<AtomicBool>,
}

#[derive(Serialize)]

struct Health {
    status : &'static str,
}
async fn health() -> Json<Health> {
    Json(Health { 
        status: "ok"
     })
}
async fn ready(State(s): State<AppState>) -> (StatusCode , Json<Health>){
     if s.ready.load(Ordering::Relaxed) {
        (StatusCode::OK, Json(Health {status : "ready"}))
     } else {
        (StatusCode :: SERVICE_UNAVAILABLE , Json(Health{status : "draining"}))
     }
}

async fn shutdown_signal(state: AppState) {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("failed to listen for ctrl+c");
    };

    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to listen for SIGTERM")
            .recv()
            .await;
    };

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    state.ready.store(false, Ordering::Relaxed);
    info!("shutdown signal received, draining...");
}

async fn slow() -> &'static str {
    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
    "done"
}

#[tokio::main]
async fn main(){

    tracing_subscriber::fmt()
      .with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "info,tower_http=debug".into()),
      ).init();


     
   let state = AppState { ready: Arc::new(AtomicBool::new(false)) };

    let app = Router::new()
    .route("/health", get(health))
    .route("/ready", get(ready))
    .route("/slow" , get(slow))
    .layer(TraceLayer::new_for_http())
    .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080")
      .await
      .unwrap();
       

    axum::serve(listener, app)
    .with_graceful_shutdown(shutdown_signal(state))
    .await
    .unwrap();  
 
     
}