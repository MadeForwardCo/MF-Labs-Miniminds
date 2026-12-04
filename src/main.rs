//! MF Labs – Miniminds server binary.
//!
//! Environment:
//!   HOST           bind address   (default 127.0.0.1)
//!   PORT           bind port      (default 8090)
//!   DATA_DIR       directory for the SQLite DB (default: current dir)
//!   DATABASE_PATH  full DB file path (overrides DATA_DIR)
//!   MODEL_API_URL  OpenAI-compatible base URL, e.g. http://127.0.0.1:11434/v1
//!                  (unset = offline stub responder, clearly labelled)
//!   MODEL_NAME     model name sent to the endpoint (default spark-local)

use miniminds::{build_router, make_state, Config};

#[tokio::main]
async fn main() {
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8090);
    let db_path = match std::env::var("DATABASE_PATH") {
        Ok(p) if !p.trim().is_empty() => p,
        _ => {
            let dir = std::env::var("DATA_DIR").unwrap_or_else(|_| ".".to_string());
            format!("{}/miniminds.db", dir.trim_end_matches('/'))
        }
    };
    let cfg = Config::from_env();
    let model_note = match &cfg.model_api_url {
        Some(u) => format!("model endpoint: {u} (model {})", cfg.model_name),
        None => "model endpoint: not configured — offline stub responder".to_string(),
    };
    let state = match make_state(&db_path, cfg) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("FATAL: {e}");
            std::process::exit(1);
        }
    };
    let app = build_router(state);
    let listener = match tokio::net::TcpListener::bind((host.as_str(), port)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("FATAL: cannot bind {host}:{port}: {e}");
            std::process::exit(1);
        }
    };
    println!("MF Labs – Miniminds listening on http://{host}:{port}");
    println!("Database: {db_path}");
    println!("{model_note}");
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
    {
        eprintln!("server error: {e}");
        std::process::exit(1);
    }
}
