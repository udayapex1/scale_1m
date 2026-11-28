use axum::{routing::get, Json, Router};
use serde::Serialize;
use axum::{extract::State, http::StatusCode};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};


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

#[tokio::main]
async fn main(){
     
   let state = AppState { ready: Arc::new(AtomicBool::new(false)) };

    let app = Router::new()
    .route("/health", get(health))
    .route("/ready", get(ready))
    .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080")
      .await
      .unwrap();
       
 
      axum::serve(listener , app).await.unwrap();
}