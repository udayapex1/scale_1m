use axum::{routing::get, Json, Router};
use serde::Serialize;
use axum::{extract::State, http::StatusCode};
use std::sync::{atomic::{AtomicBool, Ordering ,AtomicU64}, Arc};
use tokio::signal;
use tower_http::trace::TraceLayer;
use tracing::info;
use axum::http::header;
use axum::{extract::Request, middleware::{self, Next}, response::Response};

#[derive(Clone)]
struct AppState {
    ready: Arc<AtomicBool>,
     requests: Arc<AtomicU64>,
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

async fn health() -> ([(header::HeaderName, &'static str); 1], &'static str) {
    ([(header::CONTENT_TYPE, "application/json")], r#"{"status":"ok"}"#)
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



async fn count_requests(State(s): State<AppState>, req: Request, next: Next) -> Response {
    s.requests.fetch_add(1, Ordering::Relaxed);
    next.run(req).await
}
async fn metrics(State(s): State<AppState>) -> String {
    format!("requests_total {}\n", s.requests.load(Ordering::Relaxed))
}

#[tokio::main]
async fn main(){

    tracing_subscriber::fmt()
      .with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "info,tower_http=debug".into()),
      ).init();


     
   let state = AppState { 
    ready: Arc::new(AtomicBool::new(true)),
     requests: Arc::new(AtomicU64::new(0))
 };

    let app = Router::new()
    .route("/health", get(health))
    .route("/ready", get(ready))
    .route("/metrics", get(metrics))
    .layer(TraceLayer::new_for_http())
     .layer(middleware::from_fn_with_state(state.clone(), count_requests))  
    .with_state(state.clone());

let addr = std::env::var("ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
info!("listening on {addr}");
       

    axum::serve(listener, app)
    .with_graceful_shutdown(shutdown_signal(state))
    .await
    .unwrap();  
 
     
}