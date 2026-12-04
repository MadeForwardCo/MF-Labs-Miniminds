//! Server-side-rendered HTML UI (Leptos SSR) + HTML form handlers.
//! Classic multi-page app: forms POST and redirect, so every feature
//! works with no client-side JavaScript framework at runtime.

use crate::db;
use crate::{handle_chat, AppState};
use axum::{
    extract::{Path, Query, State},
    response::{Html, Redirect},
};
use leptos::prelude::*;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Form parsing (application/x-www-form-urlencoded, repeated keys supported)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct FormData(pub HashMap<String, Vec<String>>);

impl FormData {
    pub fn get(&self, key: &str) -> String {
        self.0
            .get(key)
            .and_then(|v| v.first())
            .cloned()
            .unwrap_or_default()
    }
    pub fn get_opt(&self, key: &str) -> Option<String> {
        let v = self.get(key);
        if v.trim().is_empty() {
            None
        } else {
            Some(v)
        }
    }
    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }
    pub fn all(&self, key: &str) -> Vec<String> {
        self.0.get(key).cloned().unwrap_or_default()
    }
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(b) = u8::from_str_radix(hex, 16) {
                    out.push(b);
                    i += 2;
                } else {
                    out.push(bytes[i]);
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn parse_form(body: &str) -> FormData {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for pair in body.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (url_decode(k), url_decode(v)),
            None => (url_decode(pair), String::new()),
        };
        map.entry(k).or_default().push(v);
    }
    FormData(map)
}

// ---------------------------------------------------------------------------
// Layout + styling (Made Forward Co palette — see BRANDING.md)
// ---------------------------------------------------------------------------

pub const CSS: &str = r#"
:root{--navy:#0C2436;--amber:#F59E0B;--paper:#F7F4EE;--surface:#FFFFFF;--ink:#17222B;--muted:#5B6B78;--green:#1E9E6A;--red:#D64545;--line:#E3DED2}
*{box-sizing:border-box}
body{margin:0;font-family:-apple-system,'Segoe UI',Roboto,'Helvetica Neue',Arial,sans-serif;background:var(--paper);color:var(--ink)}
a{color:var(--navy);font-weight:600;text-decoration:none}
a:hover{text-decoration:underline}
header.top{background:var(--navy);color:#fff;padding:10px 18px;display:flex;align-items:center;gap:14px;flex-wrap:wrap}
.logo{display:flex;align-items:center;gap:10px;color:#fff}
.logo:hover{text-decoration:none}
.monogram{background:var(--amber);color:#fff;font-weight:800;border-radius:9px;width:38px;height:38px;display:flex;align-items:center;justify-content:center;font-size:17px;letter-spacing:.5px}
.wordmark{font-size:18px;font-weight:800;line-height:1.1}
.company{font-size:11px;color:#C9D4DC;font-weight:500}
nav.tabs{background:var(--navy);padding:0 12px 10px;display:flex;gap:4px;flex-wrap:wrap}
nav.tabs a{color:#C9D4DC;padding:6px 11px;border-radius:7px;font-size:13.5px;font-weight:600}
nav.tabs a.active{background:var(--amber);color:#fff}
nav.tabs a:hover{text-decoration:none;background:rgba(255,255,255,.14)}
nav.tabs a.active:hover{background:var(--amber)}
main{max-width:1240px;margin:0 auto;padding:18px}
h1{font-size:22px;margin:4px 0 12px;color:var(--navy)}
h2{font-size:16.5px;margin:18px 0 8px;color:var(--navy)}
.card{background:var(--surface);border:1px solid var(--line);border-radius:11px;padding:14px 16px;margin-bottom:14px}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:12px}
.split{display:grid;grid-template-columns:minmax(320px,5fr) minmax(320px,7fr);gap:16px;align-items:start}
@media(max-width:900px){.split{grid-template-columns:1fr}}
.msg{border-radius:10px;padding:9px 12px;margin-bottom:9px;white-space:pre-wrap;word-break:break-word;font-size:14px;line-height:1.45}
.msg.user{background:#EAF0F5;border:1px solid #D3DEE7}
.msg.assistant{background:#FFF7E8;border:1px solid #F0DFBB}
.msg .who{font-size:11.5px;font-weight:700;color:var(--muted);margin-bottom:3px;text-transform:uppercase;letter-spacing:.4px}
.decision{background:#0C2436;color:#E8EEF2;border-radius:10px;padding:11px 13px;font-size:13.5px;margin-bottom:12px}
.decision b{color:var(--amber)}
.bar{height:8px;background:#2A4356;border-radius:4px;margin:3px 0 8px;overflow:hidden}
.bar>i{display:block;height:100%;background:var(--amber)}
label{display:block;font-size:12.5px;font-weight:700;color:var(--muted);margin:9px 0 3px}
input[type=text],input[type=url],select,textarea{width:100%;padding:8px 10px;border:1px solid #C9C2B2;border-radius:8px;font:inherit;font-size:14px;background:#fff;color:var(--ink)}
textarea{min-height:84px}
button,.btn{display:inline-block;background:var(--navy);color:#fff;border:0;border-radius:8px;padding:8px 14px;font:inherit;font-size:13.5px;font-weight:700;cursor:pointer}
button:hover,.btn:hover{background:#14344C;text-decoration:none}
button.amber{background:var(--amber)}button.amber:hover{background:#D98A06}
button.danger{background:var(--red)}button.danger:hover{background:#B93737}
button.ghost{background:#E8E2D2;color:var(--ink)}button.ghost:hover{background:#DCD4BE}
.badge{display:inline-block;padding:2px 8px;border-radius:20px;font-size:11.5px;font-weight:700;background:#EAF0F5;color:var(--navy)}
.badge.up{background:#E2F4EA;color:#146C46}.badge.down{background:#FBE7E7;color:#9E2B2B}
.badge.amber{background:#FDF0DA;color:#8F6104}.badge.off{background:#ECE9E0;color:var(--muted)}
table{width:100%;border-collapse:collapse;font-size:14px}
th,td{text-align:left;padding:7px 8px;border-bottom:1px solid var(--line);vertical-align:top}
.muted{color:var(--muted);font-size:13px}
.small{font-size:12.5px}
iframe.embed{width:100%;height:520px;border:1px solid var(--line);border-radius:10px;background:#fff}
.checks{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:2px 12px}
.checks label{display:flex;gap:7px;align-items:center;font-weight:500;color:var(--ink);font-size:13.5px;margin:3px 0}
.checks input{width:auto}
.meter{height:16px;background:#E8E2D2;border-radius:8px;overflow:hidden}
.meter>i{display:block;height:100%;background:var(--green)}
.kpis{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:12px}
.kpi{background:var(--surface);border:1px solid var(--line);border-radius:11px;padding:12px 14px}
.kpi .n{font-size:24px;font-weight:800;color:var(--navy)}
.kpi .l{font-size:12px;color:var(--muted);font-weight:700;text-transform:uppercase;letter-spacing:.4px}
.spark{border:2px solid var(--amber);background:#FFF7E8}
pre.md{background:#FBFAF6;border:1px solid var(--line);border-radius:9px;padding:12px;white-space:pre-wrap;font-size:13.5px;line-height:1.5}
.rendered{font-size:14.5px;line-height:1.55}
.rendered h1{font-size:20px}.rendered h2{font-size:17px}.rendered h3{font-size:15px}
.inline{display:inline}
.row{display:flex;gap:8px;flex-wrap:wrap;align-items:center}
.mt{margin-top:10px}.mb{margin-bottom:10px}
.pills{margin-left:auto;display:flex;gap:7px;flex-wrap:wrap}
.pill{display:inline-flex;align-items:center;gap:6px;background:rgba(255,255,255,.12);color:#E8EEF2;border-radius:20px;padding:4px 11px;font-size:12px;font-weight:700}
.pill.lean{background:var(--amber);color:#fff}
.dot{width:9px;height:9px;border-radius:50%;display:inline-block;flex:none}
.dot.on{background:var(--green)}.dot.off{background:#B9B2A0}.dot.up{background:var(--green)}.dot.down{background:var(--red)}.dot.unknown{background:#B9B2A0}
.strip{background:#FFF7E8;border-bottom:1px solid #F0DFBB;padding:7px 18px;font-size:13px;color:var(--ink);display:flex;gap:8px;flex-wrap:wrap;align-items:center}
.strip b{color:var(--navy)}
.strip .arr{color:var(--amber);font-weight:800}
.shell{display:grid;grid-template-columns:380px minmax(0,1fr);gap:16px;align-items:start}
@media(max-width:980px){.shell{grid-template-columns:1fr}}
.chatcol{position:sticky;top:12px}
@media(max-width:980px){.chatcol{position:static}}
.tabs2{display:flex;gap:4px;flex-wrap:wrap;margin-bottom:14px}
.tabs2 a{background:#E8E2D2;color:var(--ink);padding:7px 13px;border-radius:8px;font-size:13.5px;font-weight:700}
.tabs2 a.active{background:var(--navy);color:#fff}
.tabs2 a:hover{text-decoration:none;filter:brightness(1.05)}
.chips{display:flex;gap:6px;flex-wrap:wrap;margin:10px 0 2px}
.chip{background:#EAF0F5;color:var(--navy);border:1px solid #D3DEE7;border-radius:16px;padding:5px 11px;font-size:12.5px;font-weight:700;cursor:pointer}
.chip:hover{background:#DCE7F0}
.reviewcard{border:2px solid var(--amber);background:#FFFDF6;border-radius:11px;padding:13px 15px;margin-bottom:12px}
.reviewcard .rt{font-weight:800;color:var(--navy);font-size:15px}
.botcard h3{margin:0 0 2px;font-size:15.5px}
.hbadge{display:inline-block;background:#EAF0F5;color:var(--navy);border-radius:6px;padding:1px 7px;font-size:11.5px;font-weight:700}
@media(max-width:700px){table{display:block;overflow-x:auto}}
"#;

const NAV: &[(&str, &str)] = &[
    ("Console", "/"),
    ("LLM Preview", "/preview"),
    ("Structure", "/structure"),
    ("Miniminds", "/miniminds"),
    ("Spaces", "/spaces"),
    ("Reviews", "/reviews"),
    ("Connectors", "/connectors"),
    ("Wrappers & Embeds", "/embeds"),
    ("MCP", "/mcp"),
    ("Deployment", "/deployment"),
];

pub fn layout(active: &str, content_html: String) -> String {
    let mut nav = String::new();
    for (label, href) in NAV {
        let cls = if *label == active {
            " class=\"active\""
        } else {
            ""
        };
        nav.push_str(&format!("<a href=\"{href}\"{cls}>{label}</a>"));
    }
    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>MF Labs – Miniminds</title><style>{CSS}</style></head><body>\
         <header class=\"top\"><a class=\"logo\" href=\"/\">\
         <span class=\"monogram\">MF</span>\
         <span><span class=\"wordmark\">MF Labs – Miniminds</span><br>\
         <span class=\"company\">Made Forward Co · Spark + the Miniminds</span></span></a>\
         <span class=\"pills\">\
         <span class=\"pill\"><span class=\"dot on\"></span>Spark online</span>\
         <span class=\"pill\">Routing · Laya-style reflex</span>\
         <span class=\"pill lean\">Lean core</span>\
         </span></header>\
         <nav class=\"tabs\">{nav}</nav><main>{content_html}</main>\
         <footer style=\"max-width:1240px;margin:0 auto;padding:0 18px 22px\" class=\"muted small\">\
         MF Labs – Miniminds · single-binary Rust webapp (Axum + Leptos + SQLite) · core is native; wrappers and embeds stay outside the core.\
         </footer></body></html>"
    )
}

pub fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

pub fn health_badge(status: &str) -> String {
    let cls = match status {
        "up" => "badge up",
        "down" => "badge down",
        _ => "badge off",
    };
    format!("<span class=\"{cls}\">{status}</span>")
}

/// Render a leptos view to a full page.
pub fn page(active: &str, view_html: String) -> Html<String> {
    Html(layout(active, view_html))
}

// ---------------------------------------------------------------------------
// Wireframe shell: routing strip + always-visible chat + 4 tabs
// (MF Labs wireframe, frame 1 — see PLAN.md / wireframe-decisions)
// ---------------------------------------------------------------------------

fn excerpt(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        format!("{t}…")
    } else {
        t
    }
}

/// The thin routing strip shown under the header on every tab:
/// signal → routing decision → minimind → output.
pub fn strip_html(conn: &rusqlite::Connection) -> String {
    let messages = db::list_messages(conn, 50).unwrap_or_default();
    let decision = db::last_decision(conn).ok().flatten();
    let last_user = messages
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .map(|m| excerpt(&m.content, 60));
    let last_out = messages
        .iter()
        .rev()
        .find(|m| m.role == "assistant")
        .map(|m| excerpt(&m.content, 60));
    match (last_user, decision, last_out) {
        (Some(signal), Some(d), Some(out)) => {
            let p = d
                .scores
                .get(&d.chosen)
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            format!(
                "<div class=\"strip\"><span>Signal: <b>{}</b></span><span class=\"arr\">→</span>\
                 <span>Routing: <b>{} ({:.0}%)</b></span><span class=\"arr\">→</span>\
                 <span>Minimind: <b>{}</b></span><span class=\"arr\">→</span>\
                 <span>Output: <b>{}</b></span></div>",
                crate::web2::escape_html(&signal),
                crate::web2::escape_html(&d.chosen),
                p * 100.0,
                crate::web2::escape_html(&d.chosen),
                crate::web2::escape_html(&out),
            )
        }
        _ => "<div class=\"strip\"><span>Signal → <b>Routing</b> → Minimind → Output — send a chat message and Spark's route will appear here.</span></div>".to_string(),
    }
}

/// The always-visible left chat panel: thread, standout review cards,
/// quick-task chips, and the input.
pub fn chat_panel(conn: &rusqlite::Connection) -> String {
    let messages = db::list_messages(conn, 30).unwrap_or_default();
    let reviews = db::list_reviews(conn).unwrap_or_default();
    let spaces = db::list_spaces(conn).unwrap_or_default();
    let msgs: Vec<_> = messages
        .iter()
        .map(|m| {
            let who = if m.role == "user" {
                "You".to_string()
            } else {
                format!(
                    "Spark → {}",
                    m.minimind_id.clone().unwrap_or_else(|| "spark".to_string())
                )
            };
            let cls = if m.role == "user" {
                "msg user"
            } else {
                "msg assistant"
            };
            let content = m.content.clone();
            view! { <div class={cls}><div class="who">{who}</div>{content}</div> }
        })
        .collect();
    let review_cards: Vec<_> = reviews
        .iter()
        .filter(|r| r.status == "pending")
        .map(|r| {
            let approve = format!("/form/reviews/{}/approve", r.id);
            let decline = format!("/form/reviews/{}/decline", r.id);
            let space = spaces
                .iter()
                .find(|s| s.id == r.space_id)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| format!("space #{}", r.space_id));
            view! {
                <div class="reviewcard">
                    <div class="rt">{r.title.clone()}</div>
                    <div class="small muted">"Draft by " {r.proposed_by.clone()} " → " {space}</div>
                    <pre class="md">{r.body_md.clone()}</pre>
                    <div class="row">
                        <form method="post" action={approve} class="inline"><button type="submit" class="amber">"Approve & save"</button></form>
                        <form method="post" action={decline} class="inline"><button type="submit" class="danger">"Decline"</button></form>
                    </div>
                </div>
            }
        })
        .collect();
    let chips: Vec<_> = [
        "Audit the SEO of a local roofing company website",
        "Write code for a small contact-form endpoint",
        "Design a logo concept for a plumbing company",
        "Research my top competitor's pricing",
    ]
    .iter()
    .map(|preset| {
        let v = preset.to_string();
        view! {
            <form method="post" action="/form/chat" class="inline">
                <input type="hidden" name="content" value={v}/>
                <button type="submit" class="chip">{preset.to_string()}</button>
            </form>
        }
    })
    .collect();
    view! {
        <div class="card">
            <h2 style="margin-top:0">"Chat with Spark"</h2>
            {msgs}
            {review_cards}
            <div class="chips">{chips}</div>
            <form method="post" action="/form/chat">
                <label for="content">"Message"</label>
                <textarea id="content" name="content" placeholder="Ask for SEO help, code, a design… or start with draft: Title :: body to propose a page draft" required></textarea>
                <div class="mt"><button type="submit" class="amber">"Send to Spark"</button></div>
            </form>
            <p class="muted small">"Start a message with " <b>"draft:"</b> " and it becomes a review-before-save proposal — it appears as a card right here in chat."</p>
        </div>
    }
    .to_html()
}

/// The 4 wireframe tabs for the right-hand side of the shell.
pub fn tabs_bar(active: &str) -> String {
    let tabs = [
        ("LLM Preview", "/"),
        ("Structure", "/structure"),
        ("Wrappers & Embeds", "/embeds"),
        ("Deployment", "/deployment"),
    ];
    let mut out = String::from("<div class=\"tabs2\">");
    for (label, href) in tabs {
        let cls = if label == active {
            " class=\"active\""
        } else {
            ""
        };
        out.push_str(&format!("<a href=\"{href}\"{cls}>{label}</a>"));
    }
    out.push_str("</div>");
    out
}

/// Compose a full shell page: header (brand + pills) and top nav come
/// from `layout`; then the routing strip, then chat-left + tabs-right.
pub fn shell(active_tab: &str, strip: String, chat: String, right: String) -> Html<String> {
    let content = format!(
        "{strip}<div class=\"shell\"><aside class=\"chatcol\">{chat}</aside><section>{}{}</section></div>",
        tabs_bar(active_tab),
        right
    );
    Html(layout(active_tab, content))
}

// ---------------------------------------------------------------------------
// Console (chat left + right panel)
// ---------------------------------------------------------------------------

pub async fn console_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let strip = strip_html(&conn);
    let chat = chat_panel(&conn);
    let decision = db::last_decision(&conn).ok().flatten();
    let stats = db::deployment_stats(&conn).ok();
    let spaces = db::list_spaces(&conn).unwrap_or_default();
    drop(conn);

    let decision_card = match &decision {
        Some(d) => {
            let chosen = d.chosen.clone();
            let reason = d.reason.clone();
            let top: Vec<_> = d
                .scores
                .as_object()
                .map(|o| {
                    let mut v: Vec<(String, f64)> = o
                        .iter()
                        .filter_map(|(k, val)| val.as_f64().map(|f| (k.clone(), f)))
                        .collect();
                    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                    v.into_iter().take(4).collect()
                })
                .unwrap_or_default();
            let bars: Vec<_> = top
                .into_iter()
                .map(|(k, v)| {
                    let w = format!("width:{:.1}%", v * 100.0);
                    view! { <div>{k.clone()} " — " {pct(v)}<div class="bar"><i style={w}></i></div></div> }
                })
                .collect();
            view! {
                <div class="decision">
                    <div>"Spark routed to " <b>{chosen}</b></div>
                    <div class="small" style="margin:4px 0 8px">{reason}</div>
                    {bars}
                    <div class="small"><a href="/preview" style="color:#F5C169">"Full LLM Preview →"</a></div>
                </div>
            }
            .into_any()
        }
        None => view! { <div class="decision">"No routing decision yet — send a message and Spark will route it."</div> }.into_any(),
    };

    let space_options: Vec<_> = spaces
        .iter()
        .map(|s| view! { <option value={s.id.to_string()}>{s.name.clone()}</option> })
        .collect();

    let fleet_line = match &stats {
        Some(s) => format!(
            "{} of {} Miniminds enabled · {} pending reviews · {} connectors ({} up) · {} tasks today",
            s.miniminds_enabled, s.miniminds_total, s.reviews_pending, s.connectors_total,
            s.connectors_up, s.tasks_today
        ),
        None => String::new(),
    };

    let right = view! {
        <div>
            {decision_card}
            <div class="card">
                <h2 style="margin-top:0">"Right now"</h2>
                <p>{fleet_line}</p>
                <p class="muted small">"This is the LLM Preview tab of the console: Spark's last routing decision, with probabilities. The full preview — model status, last output, message log — is one click away."</p>
                <div class="row">
                    <a class="btn" href="/preview">"Full LLM Preview"</a>
                    <a class="btn" href="/reviews">"Reviews"</a>
                    <a class="btn" href="/spaces">"Spaces"</a>
                </div>
            </div>
            <div class="card">
                <h2 style="margin-top:0">"Propose a page draft"</h2>
                <form method="post" action="/form/reviews">
                    <label for="dtitle">"Title"</label>
                    <input type="text" id="dtitle" name="title" required/>
                    <label for="dbody">"Body (markdown)"</label>
                    <textarea id="dbody" name="body_md" required></textarea>
                    <label for="dspace">"Space"</label>
                    <select id="dspace" name="space_id">{space_options}</select>
                    <label for="dby">"Proposed by (Minimind id)"</label>
                    <input type="text" id="dby" name="proposed_by" value="spark"/>
                    <div class="mt"><button type="submit">"Propose draft"</button></div>
                </form>
            </div>
        </div>
    }
    .to_html();
    shell("LLM Preview", strip, chat, right)
}

pub async fn form_chat(State(st): State<AppState>, body: String) -> Redirect {
    let form = parse_form(&body);
    let content = form.get("content");
    if !content.trim().is_empty() {
        let _ = handle_chat(&st, &content);
    }
    Redirect::to("/")
}

// ---------------------------------------------------------------------------
// LLM Preview
// ---------------------------------------------------------------------------

pub async fn preview_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let strip = strip_html(&conn);
    let chat = chat_panel(&conn);
    let decision = db::last_decision(&conn).ok().flatten();
    let last = db::last_assistant_message(&conn).ok().flatten();
    let messages = db::list_messages(&conn, 10).unwrap_or_default();
    drop(conn);

    let model_line = match &st.cfg.model_api_url {
        Some(u) => format!("Live model endpoint configured: {u} (model {}).", st.cfg.model_name),
        None => "No model endpoint configured (MODEL_API_URL unset) — replies are the offline stub, clearly labelled as such. Spark never fakes a live model.".to_string(),
    };

    let decision_html = match &decision {
        Some(d) => {
            let mut rows: Vec<(String, f64)> = d
                .scores
                .as_object()
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                        .collect()
                })
                .unwrap_or_default();
            rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let bars: Vec<_> = rows
                .into_iter()
                .map(|(k, v)| {
                    let w = format!("width:{:.1}%", v * 100.0);
                    view! { <div>{k.clone()} " — " {pct(v)}<div class="bar" style="background:#E8E2D2"><i style={w}></i></div></div> }
                })
                .collect();
            let chosen = d.chosen.clone();
            let reason = d.reason.clone();
            let when = db::fmt_ts(d.created_at);
            view! {
                <div class="card">
                    <h2 style="margin-top:0">"Last routing decision"</h2>
                    <p>"Chosen: " <b>{chosen}</b> " · " {when}</p>
                    <p class="muted">{reason}</p>
                    {bars}
                </div>
            }
            .into_any()
        }
        None => view! { <div class="card"><p>"No routing decisions yet. Send a chat message first."</p></div> }.into_any(),
    };

    let output = match &last {
        Some(m) => m.content.clone(),
        None => "No assistant output yet.".to_string(),
    };
    let recent: Vec<_> = messages
        .iter()
        .rev()
        .take(6)
        .map(|m| {
            let line = format!(
                "#{} · {} · {} · {}",
                m.id,
                m.role,
                m.minimind_id.clone().unwrap_or_else(|| "-".to_string()),
                db::fmt_ts(m.created_at)
            );
            view! { <div class="small muted">{line}</div> }
        })
        .collect();

    let right = view! {
        <div>
            <div class="card"><p style="margin:0">{model_line}</p></div>
            {decision_html}
            <div class="card">
                <h2 style="margin-top:0">"Last output"</h2>
                <div class="msg assistant">{output}</div>
                <h2>"Recent messages"</h2>
                {recent}
            </div>
        </div>
    }
    .to_html();
    shell("LLM Preview", strip, chat, right)
}

// ---------------------------------------------------------------------------
// Structure
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
pub struct BotQuery {
    pub bot: Option<String>,
}

pub async fn structure_page(State(st): State<AppState>, Query(q): Query<BotQuery>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let strip = strip_html(&conn);
    let chat = chat_panel(&conn);
    let bots = db::list_miniminds(&conn).unwrap_or_default();
    let selected_id = q
        .bot
        .clone()
        .filter(|id| bots.iter().any(|b| &b.id == id))
        .or_else(|| bots.first().map(|b| b.id.clone()));
    let inspector = match &selected_id {
        Some(id) => {
            let bot = bots.iter().find(|b| &b.id == id).cloned();
            let mcps = db::mcp_for_minimind(&conn, id).unwrap_or_default();
            let conns = db::connectors_for_minimind(&conn, id).unwrap_or_default();
            bot.map(|b| (b, mcps, conns))
        }
        None => None,
    };
    drop(conn);

    let cards: Vec<_> = bots
        .iter()
        .map(|b| {
            let href = format!("/structure?bot={}", b.id);
            let dot_cls = if b.enabled { "dot on" } else { "dot off" };
            view! {
                <div class="card botcard" style="margin:0">
                    <h3><span class={dot_cls}></span> " " <a href={href}>{b.name.clone()}</a></h3>
                    <div class="muted small">{b.role.clone()}</div>
                    <div class="mt"><span class="hbadge">{b.harness.clone()}</span>
                    <span class="small muted">" · " {if b.enabled { "enabled" } else { "disabled" }}</span></div>
                </div>
            }
        })
        .collect();

    let inspector_html = match inspector {
        Some((b, mcps, conns)) => {
            let mcp_items: Vec<leptos::prelude::AnyView> = if mcps.is_empty() {
                vec![view! { <li class="muted">"No MCP connections assigned."</li> }.into_any()]
            } else {
                mcps.iter()
                    .map(|m| {
                        let line = format!("{} ({}) — {}", m.name, m.transport, m.command_or_url);
                        view! { <li>{line}</li> }.into_any()
                    })
                    .collect()
            };
            let conn_items: Vec<leptos::prelude::AnyView> = if conns.is_empty() {
                vec![view! { <li class="muted">"No connectors assigned."</li> }.into_any()]
            } else {
                conns
                    .iter()
                    .map(|c| {
                        let line = format!("{} — {} — health: {}", c.name, c.kind, c.health_status);
                        view! { <li>{line}</li> }.into_any()
                    })
                    .collect()
            };
            let edit = format!("/miniminds/{}", b.id);
            let harness_action = format!("/form/miniminds/{}/harness", b.id);
            view! {
                <div class="card">
                    <h2 style="margin-top:0">"Inspector — " {b.name.clone()}</h2>
                    <table>
                        <tr><th style="width:130px">"Family"</th><td>{b.family.clone()}</td></tr>
                        <tr><th>"Role"</th><td>{b.role.clone()}</td></tr>
                        <tr><th>"Enabled"</th><td>{if b.enabled { "yes" } else { "no" }}</td></tr>
                        <tr><th>"Instructions"</th><td>{b.instructions.clone()}</td></tr>
                    </table>
                    <h2>"Harness"</h2>
                    <form method="post" action={harness_action} class="row">
                        <select name="harness" style="width:auto">{harness_options(&b.harness)}</select>
                        <button type="submit">"Save harness"</button>
                        <span class="small muted">"LangGraph is the default for thinking bots, n8n for business-action bots, Langflow is flagged prototype."</span>
                    </form>
                    <h2>"MCP connections"</h2>
                    <ul>{mcp_items}</ul>
                    <h2>"Custom app connectors"</h2>
                    <ul>{conn_items}</ul>
                    <a class="btn" href={edit}>"Edit this Minimind"</a>
                </div>
            }
            .into_any()
        }
        None => view! { <div class="card"><p>"No Miniminds yet."</p></div> }.into_any(),
    };

    let right = view! {
        <div>
            <div class="card spark">
                <h2 style="margin-top:0">"⚡ Spark — the orchestrator"</h2>
                <p style="margin:0">"Spark holds the full context, routes each message to a Minimind (see LLM Preview for the decision), and escalates back to itself when confidence is low. The Miniminds below are its tentacles: they reach out, sense and grip in the real world, semi-autonomously. Click a Minimind to inspect it."</p>
            </div>
            <div class="grid">{cards}</div>
            <div class="mt">{inspector_html}</div>
        </div>
    }
    .to_html();
    shell("Structure", strip, chat, right)
}

// ---------------------------------------------------------------------------
// Minimind roster
// ---------------------------------------------------------------------------

fn harness_options(current: &str) -> Vec<impl IntoView> {
    ["LangGraph", "n8n", "Langflow"]
        .iter()
        .map(|h| {
            let label = if *h == "Langflow" {
                "Langflow (prototype)".to_string()
            } else {
                h.to_string()
            };
            if *h == current {
                view! { <option value={h.to_string()} selected>{label}</option> }.into_any()
            } else {
                view! { <option value={h.to_string()}>{label}</option> }.into_any()
            }
        })
        .collect()
}

pub async fn miniminds_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let bots = db::list_miniminds(&conn).unwrap_or_default();
    drop(conn);
    let rows: Vec<_> = bots
        .iter()
        .map(|b| {
            let edit = format!("/miniminds/{}", b.id);
            let status = if b.enabled {
                view! { <span class="badge up">"enabled"</span> }.into_any()
            } else {
                view! { <span class="badge off">"disabled"</span> }.into_any()
            };
            view! {
                <tr>
                    <td><a href={edit}>{b.name.clone()}</a><div class="small muted">{b.id.clone()}</div></td>
                    <td>{b.family.clone()}</td>
                    <td>{b.role.clone()}</td>
                    <td>{b.harness.clone()}</td>
                    <td>{status}</td>
                </tr>
            }
        })
        .collect();
    let html = view! {
        <h1>"Miniminds"</h1>
        <div class="card">
            <table>
                <tr><th>"Name"</th><th>"Family"</th><th>"Role"</th><th>"Harness"</th><th>"Status"</th></tr>
                {rows}
            </table>
        </div>
        <div class="card">
            <h2 style="margin-top:0">"Add a Minimind"</h2>
            <form method="post" action="/form/miniminds">
                <label>"Name"</label>
                <input type="text" name="name" placeholder="mf-mm-newbot" required/>
                <label>"Family"</label>
                <input type="text" name="family" placeholder="e.g. seo, deep_research, your_new_family" required/>
                <label>"Role"</label>
                <input type="text" name="role"/>
                <label>"Instructions"</label>
                <textarea name="instructions"></textarea>
                <label>"Harness"</label>
                <select name="harness">{harness_options("LangGraph")}</select>
                <label><input type="checkbox" name="enabled" checked style="width:auto"/> " Enabled"</label>
                <div class="mt"><button type="submit">"Add Minimind"</button></div>
            </form>
        </div>
    }
    .to_html();
    page("Miniminds", html)
}

pub async fn minimind_edit_page(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let bot = db::get_minimind(&conn, &id).ok().flatten();
    let mcps = db::mcp_for_minimind(&conn, &id).unwrap_or_default();
    let conns = db::connectors_for_minimind(&conn, &id).unwrap_or_default();
    drop(conn);
    let html = match bot {
        Some(b) => {
            let update = format!("/form/miniminds/{}", b.id);
            let delete = format!("/form/miniminds/{}/delete", b.id);
            let mcp_list: Vec<_> = mcps.iter().map(|m| view! { <li>{m.name.clone()}</li> }).collect();
            let conn_list: Vec<_> = conns.iter().map(|c| view! { <li>{c.name.clone()} " (" {c.kind.clone()} ")"</li> }).collect();
            let enabled_box = if b.enabled {
                view! { <input type="checkbox" name="enabled" checked style="width:auto"/> }.into_any()
            } else {
                view! { <input type="checkbox" name="enabled" style="width:auto"/> }.into_any()
            };
            view! {
                <h1>"Edit Minimind"</h1>
                <div class="card">
                    <form method="post" action={update}>
                        <label>"Name"</label>
                        <input type="text" name="name" value={b.name.clone()} required/>
                        <label>"Family"</label>
                        <input type="text" name="family" value={b.family.clone()} required/>
                        <label>"Role"</label>
                        <input type="text" name="role" value={b.role.clone()}/>
                        <label>"Instructions"</label>
                        <textarea name="instructions">{b.instructions.clone()}</textarea>
                        <label>"Harness"</label>
                        <select name="harness">{harness_options(&b.harness)}</select>
                        <label>{enabled_box} " Enabled"</label>
                        <div class="mt row">
                            <button type="submit" class="amber">"Save changes"</button>
                        </div>
                    </form>
                    <form method="post" action={delete} class="mt">
                        <button type="submit" class="danger">"Delete this Minimind"</button>
                    </form>
                </div>
                <div class="card">
                    <h2 style="margin-top:0">"Assigned to this Minimind"</h2>
                    <p class="small muted">"Assign MCP connections on the " <a href="/mcp">"MCP"</a> " page and connectors on the " <a href="/connectors">"Connectors"</a> " page."</p>
                    <h2>"MCP connections"</h2>
                    <ul>{mcp_list}</ul>
                    <h2>"Connectors"</h2>
                    <ul>{conn_list}</ul>
                </div>
            }
            .to_html()
        }
        None => view! { <h1>"Not found"</h1><div class="card"><p>"That Minimind does not exist."</p></div> }.to_html(),
    };
    page("Miniminds", html)
}

fn minimind_input(form: &FormData) -> db::MinimindInput {
    db::MinimindInput {
        id: None,
        name: form.get("name"),
        family: form.get("family"),
        role: form.get("role"),
        instructions: form.get("instructions"),
        harness: {
            let h = form.get("harness");
            if h.is_empty() {
                "LangGraph".to_string()
            } else {
                h
            }
        },
        enabled: Some(form.has("enabled")),
    }
}

pub async fn form_minimind_create(State(st): State<AppState>, body: String) -> Redirect {
    let form = parse_form(&body);
    let input = minimind_input(&form);
    if !input.name.trim().is_empty() {
        let conn = st.db.lock().unwrap();
        let _ = db::create_minimind(&conn, &input);
    }
    Redirect::to("/miniminds")
}

pub async fn form_minimind_update(
    State(st): State<AppState>,
    Path(id): Path<String>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let input = minimind_input(&form);
    {
        let conn = st.db.lock().unwrap();
        let _ = db::update_minimind(&conn, &id, &input);
    }
    Redirect::to(&format!("/miniminds/{id}"))
}

pub async fn form_minimind_delete(State(st): State<AppState>, Path(id): Path<String>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = db::delete_minimind(&conn, &id);
    Redirect::to("/miniminds")
}

pub async fn form_minimind_harness(
    State(st): State<AppState>,
    Path(id): Path<String>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let harness = form.get("harness");
    if ["LangGraph", "n8n", "Langflow"].contains(&harness.as_str()) {
        let conn = st.db.lock().unwrap();
        let _ = db::set_harness(&conn, &id, &harness);
    }
    Redirect::to(&format!("/structure?bot={id}"))
}
