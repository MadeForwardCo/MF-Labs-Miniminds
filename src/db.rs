//! SQLite data layer for MF Labs – Miniminds.
//! All persistence for the console lives here: Miniminds, Spaces/Pages,
//! chat messages, routing decisions, review drafts, MCP connections,
//! custom app connectors and iFrame embeds.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Format a unix epoch as "YYYY-MM-DD HH:MM UTC" (civil-from-days algorithm).
pub fn fmt_ts(epoch: i64) -> String {
    if epoch <= 0 {
        return "—".to_string();
    }
    let days = epoch.div_euclid(86_400);
    let secs = epoch.rem_euclid(86_400);
    let (hh, mm) = (secs / 3600, (secs % 3600) / 60);
    // Howard Hinnant's civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC")
}

pub fn start_of_today_epoch() -> i64 {
    let n = now_epoch();
    n - n.rem_euclid(86_400)
}

// ---------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Minimind {
    pub id: String,
    pub name: String,
    pub family: String,
    pub role: String,
    pub instructions: String,
    pub harness: String,
    pub enabled: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinimindInput {
    pub id: Option<String>,
    pub name: String,
    pub family: String,
    pub role: String,
    pub instructions: String,
    pub harness: String,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Space {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub page_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpaceInput {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub id: i64,
    pub space_id: i64,
    pub title: String,
    pub body_md: String,
    pub source: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageInput {
    pub title: String,
    pub body_md: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub minimind_id: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    pub id: i64,
    pub message_id: i64,
    pub chosen: String,
    /// JSON object: minimind id -> probability (0.0..=1.0), keys sorted by score desc in insertion order.
    pub scores: serde_json::Value,
    pub reason: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Review {
    pub id: i64,
    pub title: String,
    pub body_md: String,
    pub space_id: i64,
    pub proposed_by: String,
    pub status: String, // pending | approved | declined
    pub created_at: i64,
    pub decided_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewInput {
    pub title: String,
    pub body_md: String,
    pub space_id: i64,
    pub proposed_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpConnection {
    pub id: i64,
    pub name: String,
    pub transport: String, // stdio | http
    pub command_or_url: String,
    pub enabled: bool,
    pub minimind_ids: Vec<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpInput {
    pub name: String,
    pub transport: String,
    pub command_or_url: String,
    pub enabled: Option<bool>,
    pub minimind_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connector {
    pub id: i64,
    pub name: String,
    pub kind: String, // fastapi_wrapper | mcp_server | rest_api | iframe_embed
    pub base_url: String,
    pub health_path: String,
    pub auth_env_name: String, // env var NAME only — never a secret value
    pub enabled: bool,
    pub health_status: String, // unknown | up | down
    pub last_checked: Option<i64>,
    pub last_error: String,
    pub minimind_ids: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorInput {
    pub name: String,
    pub kind: String,
    pub base_url: String,
    pub health_path: Option<String>,
    pub auth_env_name: Option<String>,
    pub enabled: Option<bool>,
    pub minimind_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Embed {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub kind: String,
    pub connector_id: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbedInput {
    pub name: String,
    pub url: String,
    pub kind: Option<String>,
    pub connector_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeploymentStats {
    pub miniminds_total: i64,
    pub miniminds_enabled: i64,
    pub spaces: i64,
    pub pages: i64,
    pub messages_today: i64,
    pub tasks_today: i64,
    pub reviews_pending: i64,
    pub connectors_total: i64,
    pub connectors_up: i64,
    pub embeds_total: i64,
    pub binary_mb: f64,
    pub native_estimate_gb: f64,
    pub ram_floor_gb: f64,
}

// ---------------------------------------------------------------------------
// Schema + seed
// ---------------------------------------------------------------------------

pub fn init_db(path: &str) -> rusqlite::Result<Connection> {
    let conn = if path == ":memory:" {
        Connection::open_in_memory()?
    } else {
        Connection::open(path)?
    };
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        CREATE TABLE IF NOT EXISTS miniminds (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            family TEXT NOT NULL,
            role TEXT NOT NULL DEFAULT '',
            instructions TEXT NOT NULL DEFAULT '',
            harness TEXT NOT NULL DEFAULT 'LangGraph',
            enabled INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS spaces (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS pages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            space_id INTEGER NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            body_md TEXT NOT NULL DEFAULT '',
            source TEXT NOT NULL DEFAULT 'manual',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            role TEXT NOT NULL,
            content TEXT NOT NULL,
            minimind_id TEXT,
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS decisions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            message_id INTEGER NOT NULL,
            chosen TEXT NOT NULL,
            scores_json TEXT NOT NULL,
            reason TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS reviews (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            body_md TEXT NOT NULL DEFAULT '',
            space_id INTEGER NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
            proposed_by TEXT NOT NULL DEFAULT 'spark',
            status TEXT NOT NULL DEFAULT 'pending',
            created_at INTEGER NOT NULL,
            decided_at INTEGER
        );
        CREATE TABLE IF NOT EXISTS mcp_connections (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            transport TEXT NOT NULL DEFAULT 'stdio',
            command_or_url TEXT NOT NULL DEFAULT '',
            enabled INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS minimind_mcp (
            minimind_id TEXT NOT NULL,
            mcp_id INTEGER NOT NULL,
            PRIMARY KEY (minimind_id, mcp_id)
        );
        CREATE TABLE IF NOT EXISTS connectors (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'rest_api',
            base_url TEXT NOT NULL DEFAULT '',
            health_path TEXT NOT NULL DEFAULT '/health',
            auth_env_name TEXT NOT NULL DEFAULT '',
            enabled INTEGER NOT NULL DEFAULT 1,
            health_status TEXT NOT NULL DEFAULT 'unknown',
            last_checked INTEGER,
            last_error TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS connector_assignments (
            connector_id INTEGER NOT NULL,
            minimind_id TEXT NOT NULL,
            PRIMARY KEY (connector_id, minimind_id)
        );
        CREATE TABLE IF NOT EXISTS embeds (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            url TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'app',
            connector_id INTEGER,
            created_at INTEGER NOT NULL
        );
        "#,
    )?;
    seed(&conn)?;
    Ok(conn)
}

fn seed(conn: &Connection) -> rusqlite::Result<()> {
    let now = now_epoch();
    let bots: &[(&str, &str, &str, &str, &str, &str)] = &[
        ("mf-mm-cassey", "mf-mm-cassey", "seo", "SEO specialist",
         "Owns SEO for MF Labs and the agency: audits, on-page optimisation, E-E-A-T, keyword intent mapping. Keyword research data comes from Gemini/Keyword Planner; Cassey works the receiving end — wiring priority keywords into content and pages.", "LangGraph"),
        ("mf-mm-thadeus", "mf-mm-thadeus", "software_engineer", "Coding agent",
         "Writes and reviews code for MF Labs projects. Prefers small, verified changes, runs the tests, and reports exactly what passed.", "LangGraph"),
        ("mf-mm-johnella", "mf-mm-johnella", "designer", "Creative / designer",
         "Owns look and feel: layouts, brand consistency (Made Forward Co palette), and clear visual hierarchy. Wireframe first, polish second.", "Langflow"),
        ("mf-mm-ezra", "mf-mm-ezra", "bug_hunter", "Bug hunter",
         "Hunts bugs and security issues on authorised targets only, scope first. Validates findings before reporting; never reports unproven impact.", "LangGraph"),
        ("mf-mm-nazh", "mf-mm-nazh", "penetration_tester", "Penetration tester",
         "Penetration testing on authorised engagements only. Methodical, evidence-led, and careful with scope and side effects.", "LangGraph"),
        ("mf-mm-tbd-digital-marketing", "TBD — Digital Marketing", "digital_marketing", "Digital marketing (placeholder — family not yet named)",
         "Placeholder Minimind for the digital_marketing family. Jojo names the family bots personally; this one is waiting for its name.", "n8n"),
        ("mf-mm-tbd-deep-research", "TBD — Deep Research", "deep_research", "Deep research (placeholder — family not yet named)",
         "Placeholder Minimind for the deep_research family: long-form investigation, source gathering and synthesis.", "LangGraph"),
        ("mf-mm-tbd-competitor-research", "TBD — Competitor Research", "competitor_research", "Competitor research (placeholder — family not yet named)",
         "Placeholder Minimind for the competitor_research family: tracks rival offerings, pricing and positioning.", "LangGraph"),
        ("mf-mm-tbd-scraping", "TBD — Scraping", "scraping", "Scraping (placeholder — family not yet named)",
         "Placeholder Minimind for the scraping family. Designated tools: Scrapling (extract), Agent Browser (browse), Agent Reach (reach).", "n8n"),
        ("mf-mm-tbd-seo-advanced", "TBD — SEO Advanced Strategy", "seo_advanced_strategy", "SEO advanced strategy (placeholder — may fold into Cassey; Jojo has not decided)",
         "Placeholder Minimind for seo_advanced_strategy. Open question: whether Cassey owns this family or it gets its own name.", "LangGraph"),
    ];
    for (id, name, family, role, instructions, harness) in bots {
        conn.execute(
            "INSERT OR IGNORE INTO miniminds (id, name, family, role, instructions, harness, enabled, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
            params![id, name, family, role, instructions, harness, now],
        )?;
    }

    // Seed space + welcome page (only if spaces table is empty).
    let space_count: i64 = conn.query_row("SELECT COUNT(*) FROM spaces", [], |r| r.get(0))?;
    if space_count == 0 {
        conn.execute(
            "INSERT INTO spaces (name, description, created_at, updated_at) VALUES ('Getting Started', 'Orientation for the MF Labs – Miniminds console.', ?1, ?1)",
            params![now],
        )?;
        let sid = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO pages (space_id, title, body_md, source, created_at, updated_at) VALUES (?1, 'Welcome to MF Labs – Miniminds', ?2, 'seed', ?3, ?3)",
            params![sid, WELCOME_MD, now],
        )?;
    }

    // Seed example connector + embed for the example FastAPI wrapper.
    let conn_count: i64 = conn.query_row("SELECT COUNT(*) FROM connectors", [], |r| r.get(0))?;
    if conn_count == 0 {
        conn.execute(
            "INSERT INTO connectors (name, kind, base_url, health_path, auth_env_name, enabled, health_status, last_error, created_at, updated_at)
             VALUES ('Example FastAPI Wrapper', 'fastapi_wrapper', 'http://127.0.0.1:8091', '/health', '', 1, 'unknown', '', ?1, ?1)",
            params![now],
        )?;
        let cid = conn.last_insert_rowid();
        conn.execute(
            "INSERT OR IGNORE INTO connector_assignments (connector_id, minimind_id) VALUES (?1, 'mf-mm-cassey')",
            params![cid],
        )?;
        conn.execute(
            "INSERT INTO embeds (name, url, kind, connector_id, created_at) VALUES ('Example Wrapper UI — SEO Title Check', 'http://127.0.0.1:8091/', 'wrapper_ui', ?1, ?2)",
            params![cid, now],
        )?;
    }

    // Seed one example (disabled) MCP connection assigned to Thadeus.
    let mcp_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM mcp_connections", [], |r| r.get(0))?;
    if mcp_count == 0 {
        conn.execute(
            "INSERT INTO mcp_connections (name, transport, command_or_url, enabled, created_at)
             VALUES ('Example MCP server (placeholder)', 'stdio', 'npx -y example-mcp-server', 0, ?1)",
            params![now],
        )?;
        let mid = conn.last_insert_rowid();
        conn.execute(
            "INSERT OR IGNORE INTO minimind_mcp (minimind_id, mcp_id) VALUES ('mf-mm-thadeus', ?1)",
            params![mid],
        )?;
    }
    Ok(())
}

const WELCOME_MD: &str = "# Welcome to MF Labs – Miniminds\n\nThis is the MF Labs Console: Spark orchestrates, the Miniminds do the work.\n\n- **Chat** (home): talk to Spark. Spark routes each message to the best-fit Minimind and shows its routing decision.\n- **Spaces**: working documents live here, as pages you (or a Minimind, with your approval) write.\n- **Reviews**: when a Minimind drafts a page, it lands here first. Nothing is saved until you approve it.\n- **Connectors**: connect custom apps — FastAPI wrappers, MCP servers, REST APIs, iFrame embeds — and assign them to Miniminds.\n- **Wrappers & Embeds**: wrapper UIs run in iFrames, so the Rust core stays lean and wrappers update on their own.\n\nAnti-bloat rule: only the organism core is native. Anything Spark thinks with is an API wrapper; anything a human only looks at is an embed.\n";

// ---------------------------------------------------------------------------
// Miniminds
// ---------------------------------------------------------------------------

fn row_to_minimind(r: &rusqlite::Row) -> rusqlite::Result<Minimind> {
    Ok(Minimind {
        id: r.get("id")?,
        name: r.get("name")?,
        family: r.get("family")?,
        role: r.get("role")?,
        instructions: r.get("instructions")?,
        harness: r.get("harness")?,
        enabled: r.get::<_, i64>("enabled")? != 0,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

pub fn list_miniminds(conn: &Connection) -> rusqlite::Result<Vec<Minimind>> {
    let mut stmt = conn.prepare("SELECT * FROM miniminds ORDER BY created_at, id")?;
    let rows = stmt.query_map([], row_to_minimind)?;
    rows.collect()
}

pub fn get_minimind(conn: &Connection, id: &str) -> rusqlite::Result<Option<Minimind>> {
    let mut stmt = conn.prepare("SELECT * FROM miniminds WHERE id = ?1")?;
    let mut rows = stmt.query_map(params![id], row_to_minimind)?;
    match rows.next() {
        Some(r) => Ok(Some(r?)),
        None => Ok(None),
    }
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn create_minimind(conn: &Connection, input: &MinimindInput) -> rusqlite::Result<Minimind> {
    let now = now_epoch();
    let base = input
        .id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| slugify(&input.name));
    let mut id = if base.starts_with("mf-mm-") {
        base.clone()
    } else {
        format!("mf-mm-{}", slugify(&base))
    };
    if id == "mf-mm-" || id.is_empty() {
        id = format!("mf-mm-bot-{}", now);
    }
    // de-duplicate
    let mut candidate = id.clone();
    let mut n = 2;
    while get_minimind(conn, &candidate)?.is_some() {
        candidate = format!("{}-{}", id, n);
        n += 1;
    }
    id = candidate;
    conn.execute(
        "INSERT INTO miniminds (id, name, family, role, instructions, harness, enabled, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![
            id,
            input.name,
            input.family,
            input.role,
            input.instructions,
            input.harness,
            input.enabled.unwrap_or(true) as i64,
            now
        ],
    )?;
    Ok(get_minimind(conn, &id)?.expect("just inserted"))
}

pub fn update_minimind(
    conn: &Connection,
    id: &str,
    input: &MinimindInput,
) -> rusqlite::Result<Option<Minimind>> {
    let now = now_epoch();
    let changed = conn.execute(
        "UPDATE miniminds SET name=?2, family=?3, role=?4, instructions=?5, harness=?6, enabled=?7, updated_at=?8 WHERE id=?1",
        params![
            id,
            input.name,
            input.family,
            input.role,
            input.instructions,
            input.harness,
            input.enabled.unwrap_or(true) as i64,
            now
        ],
    )?;
    if changed == 0 {
        Ok(None)
    } else {
        get_minimind(conn, id)
    }
}

/// Update only the harness of a Minimind (used by the inspector's
/// harness picker in the Structure view).
pub fn set_harness(conn: &Connection, id: &str, harness: &str) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE miniminds SET harness = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, harness, now_epoch()],
    )?;
    Ok(changed > 0)
}

pub fn delete_minimind(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    conn.execute(
        "DELETE FROM minimind_mcp WHERE minimind_id = ?1",
        params![id],
    )?;
    conn.execute(
        "DELETE FROM connector_assignments WHERE minimind_id = ?1",
        params![id],
    )?;
    Ok(conn.execute("DELETE FROM miniminds WHERE id = ?1", params![id])? > 0)
}

// ---------------------------------------------------------------------------
// Spaces & pages
// ---------------------------------------------------------------------------

pub fn list_spaces(conn: &Connection) -> rusqlite::Result<Vec<Space>> {
    let mut stmt = conn.prepare(
        "SELECT s.*, (SELECT COUNT(*) FROM pages p WHERE p.space_id = s.id) AS page_count
         FROM spaces s ORDER BY s.created_at, s.id",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Space {
            id: r.get("id")?,
            name: r.get("name")?,
            description: r.get("description")?,
            page_count: r.get("page_count")?,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    })?;
    rows.collect()
}

pub fn get_space(conn: &Connection, id: i64) -> rusqlite::Result<Option<Space>> {
    let all = list_spaces(conn)?;
    Ok(all.into_iter().find(|s| s.id == id))
}

pub fn create_space(conn: &Connection, input: &SpaceInput) -> rusqlite::Result<Space> {
    let now = now_epoch();
    conn.execute(
        "INSERT INTO spaces (name, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![
            input.name,
            input.description.clone().unwrap_or_default(),
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(get_space(conn, id)?.expect("just inserted"))
}

pub fn update_space(
    conn: &Connection,
    id: i64,
    input: &SpaceInput,
) -> rusqlite::Result<Option<Space>> {
    let now = now_epoch();
    let changed = conn.execute(
        "UPDATE spaces SET name=?2, description=?3, updated_at=?4 WHERE id=?1",
        params![
            id,
            input.name,
            input.description.clone().unwrap_or_default(),
            now
        ],
    )?;
    if changed == 0 {
        Ok(None)
    } else {
        get_space(conn, id)
    }
}

pub fn delete_space(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.execute("DELETE FROM pages WHERE space_id = ?1", params![id])?;
    conn.execute("DELETE FROM reviews WHERE space_id = ?1", params![id])?;
    Ok(conn.execute("DELETE FROM spaces WHERE id = ?1", params![id])? > 0)
}

fn row_to_page(r: &rusqlite::Row) -> rusqlite::Result<Page> {
    Ok(Page {
        id: r.get("id")?,
        space_id: r.get("space_id")?,
        title: r.get("title")?,
        body_md: r.get("body_md")?,
        source: r.get("source")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

pub fn list_pages(conn: &Connection, space_id: i64) -> rusqlite::Result<Vec<Page>> {
    let mut stmt =
        conn.prepare("SELECT * FROM pages WHERE space_id = ?1 ORDER BY updated_at DESC, id DESC")?;
    let rows = stmt.query_map(params![space_id], row_to_page)?;
    rows.collect()
}

pub fn get_page(conn: &Connection, id: i64) -> rusqlite::Result<Option<Page>> {
    let mut stmt = conn.prepare("SELECT * FROM pages WHERE id = ?1")?;
    let mut rows = stmt.query_map(params![id], row_to_page)?;
    match rows.next() {
        Some(r) => Ok(Some(r?)),
        None => Ok(None),
    }
}

pub fn create_page(
    conn: &Connection,
    space_id: i64,
    input: &PageInput,
    source: &str,
) -> rusqlite::Result<Page> {
    let now = now_epoch();
    conn.execute(
        "INSERT INTO pages (space_id, title, body_md, source, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![space_id, input.title, input.body_md, source, now],
    )?;
    let id = conn.last_insert_rowid();
    Ok(get_page(conn, id)?.expect("just inserted"))
}

pub fn update_page(
    conn: &Connection,
    id: i64,
    input: &PageInput,
) -> rusqlite::Result<Option<Page>> {
    let now = now_epoch();
    let changed = conn.execute(
        "UPDATE pages SET title=?2, body_md=?3, updated_at=?4 WHERE id=?1",
        params![id, input.title, input.body_md, now],
    )?;
    if changed == 0 {
        Ok(None)
    } else {
        get_page(conn, id)
    }
}

pub fn delete_page(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM pages WHERE id = ?1", params![id])? > 0)
}

// ---------------------------------------------------------------------------
// Chat messages & decisions
// ---------------------------------------------------------------------------

pub fn add_message(
    conn: &Connection,
    role: &str,
    content: &str,
    minimind_id: Option<&str>,
) -> rusqlite::Result<Message> {
    let now = now_epoch();
    conn.execute(
        "INSERT INTO messages (role, content, minimind_id, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![role, content, minimind_id, now],
    )?;
    let id = conn.last_insert_rowid();
    Ok(Message {
        id,
        role: role.to_string(),
        content: content.to_string(),
        minimind_id: minimind_id.map(|s| s.to_string()),
        created_at: now,
    })
}

pub fn list_messages(conn: &Connection, limit: i64) -> rusqlite::Result<Vec<Message>> {
    let mut stmt = conn.prepare("SELECT * FROM messages ORDER BY id DESC LIMIT ?1")?;
    let rows = stmt.query_map(params![limit], |r| {
        Ok(Message {
            id: r.get("id")?,
            role: r.get("role")?,
            content: r.get("content")?,
            minimind_id: r.get("minimind_id")?,
            created_at: r.get("created_at")?,
        })
    })?;
    let mut v: Vec<Message> = rows.collect::<rusqlite::Result<_>>()?;
    v.reverse();
    Ok(v)
}

pub fn add_decision(
    conn: &Connection,
    message_id: i64,
    chosen: &str,
    scores: &serde_json::Value,
    reason: &str,
) -> rusqlite::Result<Decision> {
    let now = now_epoch();
    let sj = scores.to_string();
    conn.execute(
        "INSERT INTO decisions (message_id, chosen, scores_json, reason, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![message_id, chosen, sj, reason, now],
    )?;
    Ok(Decision {
        id: conn.last_insert_rowid(),
        message_id,
        chosen: chosen.to_string(),
        scores: scores.clone(),
        reason: reason.to_string(),
        created_at: now,
    })
}

pub fn last_decision(conn: &Connection) -> rusqlite::Result<Option<Decision>> {
    let mut stmt = conn.prepare("SELECT * FROM decisions ORDER BY id DESC LIMIT 1")?;
    let mut rows = stmt.query_map([], |r| {
        let sj: String = r.get("scores_json")?;
        Ok(Decision {
            id: r.get("id")?,
            message_id: r.get("message_id")?,
            chosen: r.get("chosen")?,
            scores: serde_json::from_str(&sj).unwrap_or(serde_json::json!({})),
            reason: r.get("reason")?,
            created_at: r.get("created_at")?,
        })
    })?;
    match rows.next() {
        Some(r) => Ok(Some(r?)),
        None => Ok(None),
    }
}

pub fn last_assistant_message(conn: &Connection) -> rusqlite::Result<Option<Message>> {
    let mut stmt =
        conn.prepare("SELECT * FROM messages WHERE role = 'assistant' ORDER BY id DESC LIMIT 1")?;
    let mut rows = stmt.query_map([], |r| {
        Ok(Message {
            id: r.get("id")?,
            role: r.get("role")?,
            content: r.get("content")?,
            minimind_id: r.get("minimind_id")?,
            created_at: r.get("created_at")?,
        })
    })?;
    match rows.next() {
        Some(r) => Ok(Some(r?)),
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Reviews (review-before-save)
// ---------------------------------------------------------------------------

fn row_to_review(r: &rusqlite::Row) -> rusqlite::Result<Review> {
    Ok(Review {
        id: r.get("id")?,
        title: r.get("title")?,
        body_md: r.get("body_md")?,
        space_id: r.get("space_id")?,
        proposed_by: r.get("proposed_by")?,
        status: r.get("status")?,
        created_at: r.get("created_at")?,
        decided_at: r.get("decided_at")?,
    })
}

pub fn create_review(conn: &Connection, input: &ReviewInput) -> rusqlite::Result<Review> {
    let now = now_epoch();
    conn.execute(
        "INSERT INTO reviews (title, body_md, space_id, proposed_by, status, created_at) VALUES (?1, ?2, ?3, ?4, 'pending', ?5)",
        params![
            input.title,
            input.body_md,
            input.space_id,
            input.proposed_by.clone().unwrap_or_else(|| "spark".to_string()),
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    get_review(conn, id).map(|r| r.expect("just inserted"))
}

pub fn get_review(conn: &Connection, id: i64) -> rusqlite::Result<Option<Review>> {
    let mut stmt = conn.prepare("SELECT * FROM reviews WHERE id = ?1")?;
    let mut rows = stmt.query_map(params![id], row_to_review)?;
    match rows.next() {
        Some(r) => Ok(Some(r?)),
        None => Ok(None),
    }
}

pub fn list_reviews(conn: &Connection) -> rusqlite::Result<Vec<Review>> {
    let mut stmt = conn.prepare("SELECT * FROM reviews ORDER BY id DESC")?;
    let rows = stmt.query_map([], row_to_review)?;
    rows.collect()
}

/// Approve a pending review: creates the page and marks the review approved.
/// Returns the created page. Errors if the review is not pending.
pub fn approve_review(conn: &Connection, id: i64) -> rusqlite::Result<Option<Page>> {
    let review = match get_review(conn, id)? {
        Some(r) => r,
        None => return Ok(None),
    };
    if review.status != "pending" {
        return Ok(None);
    }
    let page = create_page(
        conn,
        review.space_id,
        &PageInput {
            title: review.title.clone(),
            body_md: review.body_md.clone(),
        },
        "review",
    )?;
    conn.execute(
        "UPDATE reviews SET status = 'approved', decided_at = ?2 WHERE id = ?1",
        params![id, now_epoch()],
    )?;
    Ok(Some(page))
}

pub fn decline_review(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE reviews SET status = 'declined', decided_at = ?2 WHERE id = ?1 AND status = 'pending'",
        params![id, now_epoch()],
    )?;
    Ok(changed > 0)
}

// ---------------------------------------------------------------------------
// MCP connections
// ---------------------------------------------------------------------------

fn mcp_minimind_ids(conn: &Connection, mcp_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn
        .prepare("SELECT minimind_id FROM minimind_mcp WHERE mcp_id = ?1 ORDER BY minimind_id")?;
    let rows = stmt.query_map(params![mcp_id], |r| r.get::<_, String>(0))?;
    rows.collect()
}

pub fn list_mcp(conn: &Connection) -> rusqlite::Result<Vec<McpConnection>> {
    let mut stmt = conn.prepare("SELECT * FROM mcp_connections ORDER BY id")?;
    let base = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>("id")?,
                r.get::<_, String>("name")?,
                r.get::<_, String>("transport")?,
                r.get::<_, String>("command_or_url")?,
                r.get::<_, i64>("enabled")?,
                r.get::<_, i64>("created_at")?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (id, name, transport, command_or_url, enabled, created_at) in base {
        out.push(McpConnection {
            minimind_ids: mcp_minimind_ids(conn, id)?,
            id,
            name,
            transport,
            command_or_url,
            enabled: enabled != 0,
            created_at,
        });
    }
    Ok(out)
}

pub fn create_mcp(conn: &Connection, input: &McpInput) -> rusqlite::Result<McpConnection> {
    let now = now_epoch();
    conn.execute(
        "INSERT INTO mcp_connections (name, transport, command_or_url, enabled, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            input.name,
            input.transport,
            input.command_or_url,
            input.enabled.unwrap_or(true) as i64,
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    set_mcp_assignments(conn, id, input.minimind_ids.as_deref().unwrap_or(&[]))?;
    Ok(list_mcp(conn)?
        .into_iter()
        .find(|m| m.id == id)
        .expect("just inserted"))
}

pub fn set_mcp_assignments(
    conn: &Connection,
    mcp_id: i64,
    minimind_ids: &[String],
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM minimind_mcp WHERE mcp_id = ?1",
        params![mcp_id],
    )?;
    for mid in minimind_ids {
        conn.execute(
            "INSERT OR IGNORE INTO minimind_mcp (minimind_id, mcp_id) VALUES (?1, ?2)",
            params![mid, mcp_id],
        )?;
    }
    Ok(())
}

pub fn update_mcp(
    conn: &Connection,
    id: i64,
    input: &McpInput,
) -> rusqlite::Result<Option<McpConnection>> {
    let changed = conn.execute(
        "UPDATE mcp_connections SET name=?2, transport=?3, command_or_url=?4, enabled=?5 WHERE id=?1",
        params![
            id,
            input.name,
            input.transport,
            input.command_or_url,
            input.enabled.unwrap_or(true) as i64
        ],
    )?;
    if changed == 0 {
        return Ok(None);
    }
    if let Some(ids) = &input.minimind_ids {
        set_mcp_assignments(conn, id, ids)?;
    }
    Ok(list_mcp(conn)?.into_iter().find(|m| m.id == id))
}

pub fn delete_mcp(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.execute("DELETE FROM minimind_mcp WHERE mcp_id = ?1", params![id])?;
    Ok(conn.execute("DELETE FROM mcp_connections WHERE id = ?1", params![id])? > 0)
}

pub fn mcp_for_minimind(
    conn: &Connection,
    minimind_id: &str,
) -> rusqlite::Result<Vec<McpConnection>> {
    Ok(list_mcp(conn)?
        .into_iter()
        .filter(|m| m.minimind_ids.iter().any(|x| x == minimind_id))
        .collect())
}

// ---------------------------------------------------------------------------
// Custom app connectors
// ---------------------------------------------------------------------------

fn connector_minimind_ids(conn: &Connection, connector_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT minimind_id FROM connector_assignments WHERE connector_id = ?1 ORDER BY minimind_id",
    )?;
    let rows = stmt.query_map(params![connector_id], |r| r.get::<_, String>(0))?;
    rows.collect()
}

fn row_to_connector(conn: &Connection, r: &rusqlite::Row) -> rusqlite::Result<Connector> {
    let id: i64 = r.get("id")?;
    Ok(Connector {
        minimind_ids: connector_minimind_ids(conn, id).unwrap_or_default(),
        id,
        name: r.get("name")?,
        kind: r.get("kind")?,
        base_url: r.get("base_url")?,
        health_path: r.get("health_path")?,
        auth_env_name: r.get("auth_env_name")?,
        enabled: r.get::<_, i64>("enabled")? != 0,
        health_status: r.get("health_status")?,
        last_checked: r.get("last_checked")?,
        last_error: r.get("last_error")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

pub fn list_connectors(conn: &Connection) -> rusqlite::Result<Vec<Connector>> {
    let mut stmt = conn.prepare("SELECT * FROM connectors ORDER BY id")?;
    let mut rows = stmt.query([])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        out.push(row_to_connector(conn, r)?);
    }
    Ok(out)
}

pub fn get_connector(conn: &Connection, id: i64) -> rusqlite::Result<Option<Connector>> {
    let mut stmt = conn.prepare("SELECT * FROM connectors WHERE id = ?1")?;
    let mut rows = stmt.query(params![id])?;
    match rows.next()? {
        Some(r) => Ok(Some(row_to_connector(conn, r)?)),
        None => Ok(None),
    }
}

pub fn create_connector(conn: &Connection, input: &ConnectorInput) -> rusqlite::Result<Connector> {
    let now = now_epoch();
    conn.execute(
        "INSERT INTO connectors (name, kind, base_url, health_path, auth_env_name, enabled, health_status, last_error, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'unknown', '', ?7, ?7)",
        params![
            input.name,
            input.kind,
            input.base_url,
            input.health_path.clone().unwrap_or_else(|| "/health".to_string()),
            input.auth_env_name.clone().unwrap_or_default(),
            input.enabled.unwrap_or(true) as i64,
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    set_connector_assignments(conn, id, input.minimind_ids.as_deref().unwrap_or(&[]))?;
    Ok(get_connector(conn, id)?.expect("just inserted"))
}

pub fn set_connector_assignments(
    conn: &Connection,
    connector_id: i64,
    minimind_ids: &[String],
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM connector_assignments WHERE connector_id = ?1",
        params![connector_id],
    )?;
    for mid in minimind_ids {
        conn.execute(
            "INSERT OR IGNORE INTO connector_assignments (connector_id, minimind_id) VALUES (?1, ?2)",
            params![connector_id, mid],
        )?;
    }
    Ok(())
}

pub fn update_connector(
    conn: &Connection,
    id: i64,
    input: &ConnectorInput,
) -> rusqlite::Result<Option<Connector>> {
    let now = now_epoch();
    let changed = conn.execute(
        "UPDATE connectors SET name=?2, kind=?3, base_url=?4, health_path=?5, auth_env_name=?6, enabled=?7, updated_at=?8 WHERE id=?1",
        params![
            id,
            input.name,
            input.kind,
            input.base_url,
            input.health_path.clone().unwrap_or_else(|| "/health".to_string()),
            input.auth_env_name.clone().unwrap_or_default(),
            input.enabled.unwrap_or(true) as i64,
            now
        ],
    )?;
    if changed == 0 {
        return Ok(None);
    }
    if let Some(ids) = &input.minimind_ids {
        set_connector_assignments(conn, id, ids)?;
    }
    get_connector(conn, id)
}

pub fn delete_connector(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.execute(
        "DELETE FROM connector_assignments WHERE connector_id = ?1",
        params![id],
    )?;
    Ok(conn.execute("DELETE FROM connectors WHERE id = ?1", params![id])? > 0)
}

/// Flip a connector's enabled flag; returns the new state.
pub fn toggle_connector(conn: &Connection, id: i64) -> rusqlite::Result<Option<bool>> {
    let current = get_connector(conn, id)?;
    match current {
        None => Ok(None),
        Some(c) => {
            let new_state = !c.enabled;
            conn.execute(
                "UPDATE connectors SET enabled = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, new_state as i64, now_epoch()],
            )?;
            Ok(Some(new_state))
        }
    }
}

pub fn record_health(
    conn: &Connection,
    id: i64,
    up: bool,
    error: &str,
) -> rusqlite::Result<Option<Connector>> {
    conn.execute(
        "UPDATE connectors SET health_status=?2, last_checked=?3, last_error=?4, updated_at=?3 WHERE id=?1",
        params![id, if up { "up" } else { "down" }, now_epoch(), error],
    )?;
    get_connector(conn, id)
}

pub fn connectors_for_minimind(
    conn: &Connection,
    minimind_id: &str,
) -> rusqlite::Result<Vec<Connector>> {
    Ok(list_connectors(conn)?
        .into_iter()
        .filter(|c| c.minimind_ids.iter().any(|x| x == minimind_id))
        .collect())
}

// ---------------------------------------------------------------------------
// Embeds
// ---------------------------------------------------------------------------

fn row_to_embed(r: &rusqlite::Row) -> rusqlite::Result<Embed> {
    Ok(Embed {
        id: r.get("id")?,
        name: r.get("name")?,
        url: r.get("url")?,
        kind: r.get("kind")?,
        connector_id: r.get("connector_id")?,
        created_at: r.get("created_at")?,
    })
}

pub fn list_embeds(conn: &Connection) -> rusqlite::Result<Vec<Embed>> {
    let mut stmt = conn.prepare("SELECT * FROM embeds ORDER BY id")?;
    let rows = stmt.query_map([], row_to_embed)?;
    rows.collect()
}

pub fn create_embed(conn: &Connection, input: &EmbedInput) -> rusqlite::Result<Embed> {
    let now = now_epoch();
    conn.execute(
        "INSERT INTO embeds (name, url, kind, connector_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            input.name,
            input.url,
            input.kind.clone().unwrap_or_else(|| "app".to_string()),
            input.connector_id,
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    let mut stmt = conn.prepare("SELECT * FROM embeds WHERE id = ?1")?;
    let mut rows = stmt.query_map(params![id], row_to_embed)?;
    rows.next().expect("just inserted")
}

pub fn update_embed(
    conn: &Connection,
    id: i64,
    input: &EmbedInput,
) -> rusqlite::Result<Option<Embed>> {
    let changed = conn.execute(
        "UPDATE embeds SET name=?2, url=?3, kind=?4, connector_id=?5 WHERE id=?1",
        params![
            id,
            input.name,
            input.url,
            input.kind.clone().unwrap_or_else(|| "app".to_string()),
            input.connector_id
        ],
    )?;
    if changed == 0 {
        return Ok(None);
    }
    let mut stmt = conn.prepare("SELECT * FROM embeds WHERE id = ?1")?;
    let mut rows = stmt.query_map(params![id], row_to_embed)?;
    match rows.next() {
        Some(r) => Ok(Some(r?)),
        None => Ok(None),
    }
}

pub fn delete_embed(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM embeds WHERE id = ?1", params![id])? > 0)
}

// ---------------------------------------------------------------------------
// Deployment stats
// ---------------------------------------------------------------------------

pub fn deployment_stats(conn: &Connection) -> rusqlite::Result<DeploymentStats> {
    let count = |sql: &str| -> rusqlite::Result<i64> { conn.query_row(sql, [], |r| r.get(0)) };
    let today = start_of_today_epoch();
    let messages_today: i64 = conn.query_row(
        "SELECT COUNT(*) FROM messages WHERE created_at >= ?1",
        params![today],
        |r| r.get(0),
    )?;
    let reviews_today: i64 = conn.query_row(
        "SELECT COUNT(*) FROM reviews WHERE created_at >= ?1",
        params![today],
        |r| r.get(0),
    )?;
    let binary_mb = std::env::current_exe()
        .and_then(std::fs::metadata)
        .map(|m| m.len() as f64 / 1_048_576.0)
        .unwrap_or(0.0);
    // Native estimate: the binary itself plus a 256 MB runtime allowance
    // (tokio runtime, SQLite cache, request buffers). Wrappers and embeds
    // run in their own processes and are excluded by the anti-bloat rule.
    let native_estimate_gb = (binary_mb + 256.0) / 1024.0;
    Ok(DeploymentStats {
        miniminds_total: count("SELECT COUNT(*) FROM miniminds")?,
        miniminds_enabled: count("SELECT COUNT(*) FROM miniminds WHERE enabled = 1")?,
        spaces: count("SELECT COUNT(*) FROM spaces")?,
        pages: count("SELECT COUNT(*) FROM pages")?,
        messages_today,
        tasks_today: messages_today + reviews_today,
        reviews_pending: count("SELECT COUNT(*) FROM reviews WHERE status = 'pending'")?,
        connectors_total: count("SELECT COUNT(*) FROM connectors")?,
        connectors_up: count("SELECT COUNT(*) FROM connectors WHERE health_status = 'up'")?,
        embeds_total: count("SELECT COUNT(*) FROM embeds")?,
        binary_mb,
        native_estimate_gb,
        ram_floor_gb: 10.0,
    })
}
