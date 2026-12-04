//! JSON API for MF Labs – Miniminds. Every UI feature is backed by these
//! endpoints, and the integration tests exercise them end to end.

use crate::db;
use crate::{handle_chat, AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::json;

fn err(code: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<serde_json::Value>) {
    (code, Json(json!({ "error": msg.into() })))
}

fn db_err(e: rusqlite::Error) -> (StatusCode, Json<serde_json::Value>) {
    err(
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("database error: {e}"),
    )
}

pub async fn health() -> impl IntoResponse {
    Json(
        json!({ "status": "ok", "service": "mf-labs-miniminds", "version": env!("CARGO_PKG_VERSION") }),
    )
}

// --- Miniminds -------------------------------------------------------------

pub async fn list_miniminds(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::list_miniminds(&conn) {
        Ok(v) => Json(json!(v)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn get_minimind(State(st): State<AppState>, Path(id): Path<String>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::get_minimind(&conn, &id) {
        Ok(Some(m)) => Json(json!(m)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "minimind not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn create_minimind(
    State(st): State<AppState>,
    Json(input): Json<db::MinimindInput>,
) -> impl IntoResponse {
    if input.name.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "name is required").into_response();
    }
    let conn = st.db.lock().unwrap();
    match db::create_minimind(&conn, &input) {
        Ok(m) => (StatusCode::CREATED, Json(json!(m))).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn update_minimind(
    State(st): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<db::MinimindInput>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::update_minimind(&conn, &id, &input) {
        Ok(Some(m)) => Json(json!(m)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "minimind not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn delete_minimind(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::delete_minimind(&conn, &id) {
        Ok(true) => Json(json!({ "deleted": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "minimind not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

// --- Spaces & pages --------------------------------------------------------

pub async fn list_spaces(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::list_spaces(&conn) {
        Ok(v) => Json(json!(v)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn create_space(
    State(st): State<AppState>,
    Json(input): Json<db::SpaceInput>,
) -> impl IntoResponse {
    if input.name.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "name is required").into_response();
    }
    let conn = st.db.lock().unwrap();
    match db::create_space(&conn, &input) {
        Ok(s) => (StatusCode::CREATED, Json(json!(s))).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn update_space(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<db::SpaceInput>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::update_space(&conn, id, &input) {
        Ok(Some(s)) => Json(json!(s)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "space not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn delete_space(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::delete_space(&conn, id) {
        Ok(true) => Json(json!({ "deleted": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "space not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn list_pages(
    State(st): State<AppState>,
    Path(space_id): Path<i64>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::get_space(&conn, space_id) {
        Ok(None) => err(StatusCode::NOT_FOUND, "space not found").into_response(),
        Ok(Some(_)) => match db::list_pages(&conn, space_id) {
            Ok(v) => Json(json!(v)).into_response(),
            Err(e) => db_err(e).into_response(),
        },
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn create_page(
    State(st): State<AppState>,
    Path(space_id): Path<i64>,
    Json(input): Json<db::PageInput>,
) -> impl IntoResponse {
    if input.title.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "title is required").into_response();
    }
    let conn = st.db.lock().unwrap();
    match db::get_space(&conn, space_id) {
        Ok(None) => err(StatusCode::NOT_FOUND, "space not found").into_response(),
        Ok(Some(_)) => match db::create_page(&conn, space_id, &input, "manual") {
            Ok(p) => (StatusCode::CREATED, Json(json!(p))).into_response(),
            Err(e) => db_err(e).into_response(),
        },
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn get_page(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::get_page(&conn, id) {
        Ok(Some(p)) => Json(json!(p)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "page not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn update_page(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<db::PageInput>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::update_page(&conn, id, &input) {
        Ok(Some(p)) => Json(json!(p)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "page not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn delete_page(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::delete_page(&conn, id) {
        Ok(true) => Json(json!({ "deleted": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "page not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

// --- Chat ------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct ChatInput {
    pub content: String,
}

pub async fn post_chat(
    State(st): State<AppState>,
    Json(input): Json<ChatInput>,
) -> impl IntoResponse {
    if input.content.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "content is required").into_response();
    }
    match handle_chat(&st, &input.content) {
        Ok(reply) => Json(json!({
            "user_message": reply.user_message,
            "assistant_message": reply.assistant_message,
            "decision": reply.decision,
        }))
        .into_response(),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

pub async fn last_decision(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::last_decision(&conn) {
        Ok(Some(d)) => Json(json!(d)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "no decisions yet").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn list_messages(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::list_messages(&conn, 100) {
        Ok(v) => Json(json!(v)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

// --- Reviews ---------------------------------------------------------------

pub async fn list_reviews(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::list_reviews(&conn) {
        Ok(v) => Json(json!(v)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn create_review(
    State(st): State<AppState>,
    Json(input): Json<db::ReviewInput>,
) -> impl IntoResponse {
    if input.title.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "title is required").into_response();
    }
    let conn = st.db.lock().unwrap();
    match db::get_space(&conn, input.space_id) {
        Ok(None) => err(StatusCode::NOT_FOUND, "space not found").into_response(),
        Ok(Some(_)) => match db::create_review(&conn, &input) {
            Ok(r) => (StatusCode::CREATED, Json(json!(r))).into_response(),
            Err(e) => db_err(e).into_response(),
        },
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn approve_review(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::approve_review(&conn, id) {
        Ok(Some(page)) => Json(json!({ "approved": true, "page": page })).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "review not found or not pending").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn decline_review(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::decline_review(&conn, id) {
        Ok(true) => Json(json!({ "declined": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "review not found or not pending").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

// --- MCP -------------------------------------------------------------------

pub async fn list_mcp(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::list_mcp(&conn) {
        Ok(v) => Json(json!(v)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn create_mcp(
    State(st): State<AppState>,
    Json(input): Json<db::McpInput>,
) -> impl IntoResponse {
    if input.name.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "name is required").into_response();
    }
    let conn = st.db.lock().unwrap();
    match db::create_mcp(&conn, &input) {
        Ok(m) => (StatusCode::CREATED, Json(json!(m))).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn update_mcp(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<db::McpInput>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::update_mcp(&conn, id, &input) {
        Ok(Some(m)) => Json(json!(m)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "mcp connection not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn delete_mcp(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::delete_mcp(&conn, id) {
        Ok(true) => Json(json!({ "deleted": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "mcp connection not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

// --- Custom app connectors ---------------------------------------------------

pub async fn list_connectors(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::list_connectors(&conn) {
        Ok(v) => Json(json!(v)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn get_connector(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::get_connector(&conn, id) {
        Ok(Some(c)) => Json(json!(c)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "connector not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn create_connector(
    State(st): State<AppState>,
    Json(input): Json<db::ConnectorInput>,
) -> impl IntoResponse {
    if input.name.trim().is_empty() || input.base_url.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "name and base_url are required").into_response();
    }
    let conn = st.db.lock().unwrap();
    match db::create_connector(&conn, &input) {
        Ok(c) => (StatusCode::CREATED, Json(json!(c))).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn update_connector(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<db::ConnectorInput>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::update_connector(&conn, id, &input) {
        Ok(Some(c)) => Json(json!(c)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "connector not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn delete_connector(
    State(st): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::delete_connector(&conn, id) {
        Ok(true) => Json(json!({ "deleted": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "connector not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn check_connector(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    match crate::run_health_check(&st, id) {
        Ok(Some(c)) => Json(json!(c)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "connector not found").into_response(),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

// --- Embeds ------------------------------------------------------------------

pub async fn list_embeds(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::list_embeds(&conn) {
        Ok(v) => Json(json!(v)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn create_embed(
    State(st): State<AppState>,
    Json(input): Json<db::EmbedInput>,
) -> impl IntoResponse {
    if input.name.trim().is_empty() || input.url.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "name and url are required").into_response();
    }
    let conn = st.db.lock().unwrap();
    match db::create_embed(&conn, &input) {
        Ok(e2) => (StatusCode::CREATED, Json(json!(e2))).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn update_embed(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<db::EmbedInput>,
) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::update_embed(&conn, id, &input) {
        Ok(Some(e2)) => Json(json!(e2)).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "embed not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

pub async fn delete_embed(State(st): State<AppState>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::delete_embed(&conn, id) {
        Ok(true) => Json(json!({ "deleted": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "embed not found").into_response(),
        Err(e) => db_err(e).into_response(),
    }
}

// --- Deployment ----------------------------------------------------------------

pub async fn deployment(State(st): State<AppState>) -> impl IntoResponse {
    let conn = st.db.lock().unwrap();
    match db::deployment_stats(&conn) {
        Ok(s) => Json(json!(s)).into_response(),
        Err(e) => db_err(e).into_response(),
    }
}
