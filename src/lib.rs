//! MF Labs – Miniminds: the MF Labs Console as a single-binary Rust webapp.
//!
//! Axum HTTP server + Leptos server-side-rendered UI + SQLite storage.
//! Spark (the orchestrator) routes chat to Miniminds; Spaces hold pages;
//! drafts go through review-before-save; custom apps connect through the
//! Connectors registry and surface as iFrame embeds in Wrappers & Embeds.

pub mod api;
pub mod db;
pub mod routing;
pub mod web;
pub mod web2;

use axum::{
    routing::{get, post, put},
    Router,
};
use rusqlite::Connection;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct Config {
    /// Base URL of an OpenAI-compatible model endpoint, e.g.
    /// "http://127.0.0.1:11434/v1". None = offline stub responder.
    pub model_api_url: Option<String>,
    pub model_name: String,
}

impl Config {
    pub fn from_env() -> Self {
        let url = std::env::var("MODEL_API_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let model = std::env::var("MODEL_NAME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "spark-local".to_string());
        Config {
            model_api_url: url,
            model_name: model,
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub cfg: Arc<Config>,
}

pub fn make_state(db_path: &str, cfg: Config) -> Result<AppState, String> {
    let conn =
        db::init_db(db_path).map_err(|e| format!("failed to open database '{db_path}': {e}"))?;
    Ok(AppState {
        db: Arc::new(Mutex::new(conn)),
        cfg: Arc::new(cfg),
    })
}

pub struct ChatReply {
    pub user_message: db::Message,
    pub assistant_message: db::Message,
    pub decision: Option<db::Decision>,
}

/// The chat pipeline used by both the JSON API and the HTML form:
/// persist the user message, route it with Spark, produce a reply
/// (or a review draft for `draft:` messages), persist everything.
pub fn handle_chat(state: &AppState, content: &str) -> Result<ChatReply, String> {
    let content = content.trim().to_string();
    let conn = state.db.lock().unwrap();
    let bots = db::list_miniminds(&conn).map_err(|e| e.to_string())?;
    let user_message = db::add_message(&conn, "user", &content, None).map_err(|e| e.to_string())?;

    let outcome = routing::route_message(&bots, &content);
    let (chosen_id, decision) = match &outcome {
        Some(o) => {
            let d = db::add_decision(&conn, user_message.id, &o.chosen.id, &o.scores, &o.reason)
                .map_err(|e| e.to_string())?;
            (o.chosen.id.clone(), Some(d))
        }
        None => ("spark".to_string(), None),
    };

    let trimmed = content.trim_start();
    let lower = trimmed.to_lowercase();
    let reply_text = if lower.starts_with("draft:") {
        // Review-before-save: "draft: Title :: body" proposes a page draft.
        let rest = trimmed[trimmed.find(':').unwrap() + 1..].trim();
        let (title, body) = match rest.split_once("::") {
            Some((t, b)) => (t.trim().to_string(), b.trim().to_string()),
            None => {
                let t: String = rest.chars().take(80).collect();
                (t, rest.to_string())
            }
        };
        let spaces = db::list_spaces(&conn).map_err(|e| e.to_string())?;
        match spaces.first() {
            Some(space) => {
                let review = db::create_review(
                    &conn,
                    &db::ReviewInput {
                        title: title.clone(),
                        body_md: body,
                        space_id: space.id,
                        proposed_by: Some(chosen_id.clone()),
                    },
                )
                .map_err(|e| e.to_string())?;
                format!(
                    "Draft proposed by {}: \"{}\" is waiting in Reviews (#{}) for the space \"{}\". Nothing is saved until you approve it there.",
                    chosen_id, review.title, review.id, space.name
                )
            }
            None => "No Space exists yet — create one under Spaces first, then I can propose drafts into it.".to_string(),
        }
    } else if let Some(o) = &outcome {
        routing::respond(
            state.cfg.model_api_url.as_deref(),
            &state.cfg.model_name,
            &o.chosen,
            &content,
        )
    } else {
        "No Miniminds are enabled right now, so Spark cannot route this. Enable at least one Minimind in the roster and try again.".to_string()
    };

    let assistant_message = db::add_message(&conn, "assistant", &reply_text, Some(&chosen_id))
        .map_err(|e| e.to_string())?;
    Ok(ChatReply {
        user_message,
        assistant_message,
        decision,
    })
}

/// Run a connector health check: ping base_url + health_path and record
/// the result. The ping itself happens without holding the DB lock.
pub fn run_health_check(state: &AppState, id: i64) -> Result<Option<db::Connector>, String> {
    let target = {
        let conn = state.db.lock().unwrap();
        db::get_connector(&conn, id).map_err(|e| e.to_string())?
    };
    let connector = match target {
        Some(c) => c,
        None => return Ok(None),
    };
    let (up, error) = routing::check_health(&connector.base_url, &connector.health_path);
    let conn = state.db.lock().unwrap();
    db::record_health(&conn, id, up, &error).map_err(|e| e.to_string())
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        // HTML UI
        .route("/", get(web::console_page))
        .route("/preview", get(web::preview_page))
        .route("/structure", get(web::structure_page))
        .route("/miniminds", get(web::miniminds_page))
        .route("/miniminds/{id}", get(web::minimind_edit_page))
        .route("/spaces", get(web2::spaces_page))
        .route("/spaces/{id}", get(web2::space_detail_page))
        .route("/pages/{id}", get(web2::page_edit_page))
        .route("/reviews", get(web2::reviews_page))
        .route("/connectors", get(web2::connectors_page))
        .route("/connectors/{id}", get(web2::connector_edit_page))
        .route("/embeds", get(web2::embeds_page))
        .route("/embeds/{id}", get(web2::embed_edit_page))
        .route("/mcp", get(web2::mcp_page))
        .route("/mcp/{id}", get(web2::mcp_edit_page))
        .route("/deployment", get(web2::deployment_page))
        // HTML form actions (POST + redirect)
        .route("/form/chat", post(web::form_chat))
        .route("/form/miniminds", post(web::form_minimind_create))
        .route("/form/miniminds/{id}", post(web::form_minimind_update))
        .route(
            "/form/miniminds/{id}/delete",
            post(web::form_minimind_delete),
        )
        .route(
            "/form/miniminds/{id}/harness",
            post(web::form_minimind_harness),
        )
        .route("/form/spaces", post(web2::form_space_create))
        .route("/form/spaces/{id}", post(web2::form_space_update))
        .route("/form/spaces/{id}/delete", post(web2::form_space_delete))
        .route("/form/spaces/{id}/pages", post(web2::form_page_create))
        .route("/form/pages/{id}", post(web2::form_page_update))
        .route("/form/pages/{id}/delete", post(web2::form_page_delete))
        .route("/form/reviews", post(web2::form_review_create))
        .route(
            "/form/reviews/{id}/approve",
            post(web2::form_review_approve),
        )
        .route(
            "/form/reviews/{id}/decline",
            post(web2::form_review_decline),
        )
        .route("/form/connectors", post(web2::form_connector_create))
        .route("/form/connectors/{id}", post(web2::form_connector_update))
        .route(
            "/form/connectors/{id}/delete",
            post(web2::form_connector_delete),
        )
        .route(
            "/form/connectors/{id}/check",
            post(web2::form_connector_check),
        )
        .route(
            "/form/connectors/{id}/toggle",
            post(web2::form_connector_toggle),
        )
        .route("/form/embeds", post(web2::form_embed_create))
        .route("/form/embeds/{id}", post(web2::form_embed_update))
        .route("/form/embeds/{id}/delete", post(web2::form_embed_delete))
        .route("/form/mcp", post(web2::form_mcp_create))
        .route("/form/mcp/{id}", post(web2::form_mcp_update))
        .route("/form/mcp/{id}/delete", post(web2::form_mcp_delete))
        // JSON API
        .route("/api/health", get(api::health))
        .route(
            "/api/miniminds",
            get(api::list_miniminds).post(api::create_minimind),
        )
        .route(
            "/api/miniminds/{id}",
            get(api::get_minimind)
                .put(api::update_minimind)
                .delete(api::delete_minimind),
        )
        .route("/api/spaces", get(api::list_spaces).post(api::create_space))
        .route(
            "/api/spaces/{id}",
            put(api::update_space).delete(api::delete_space),
        )
        .route(
            "/api/spaces/{id}/pages",
            get(api::list_pages).post(api::create_page),
        )
        .route(
            "/api/pages/{id}",
            get(api::get_page)
                .put(api::update_page)
                .delete(api::delete_page),
        )
        .route("/api/chat", post(api::post_chat))
        .route("/api/messages", get(api::list_messages))
        .route("/api/decisions/last", get(api::last_decision))
        .route(
            "/api/reviews",
            get(api::list_reviews).post(api::create_review),
        )
        .route("/api/reviews/{id}/approve", post(api::approve_review))
        .route("/api/reviews/{id}/decline", post(api::decline_review))
        .route("/api/mcp", get(api::list_mcp).post(api::create_mcp))
        .route(
            "/api/mcp/{id}",
            put(api::update_mcp).delete(api::delete_mcp),
        )
        .route(
            "/api/connectors",
            get(api::list_connectors).post(api::create_connector),
        )
        .route(
            "/api/connectors/{id}",
            get(api::get_connector)
                .put(api::update_connector)
                .delete(api::delete_connector),
        )
        .route("/api/connectors/{id}/check", post(api::check_connector))
        .route("/api/embeds", get(api::list_embeds).post(api::create_embed))
        .route(
            "/api/embeds/{id}",
            put(api::update_embed).delete(api::delete_embed),
        )
        .route("/api/deployment", get(api::deployment))
        .with_state(state)
}
