//! HTML pages + form handlers, part 2: Spaces & Pages, Reviews,
//! Connectors, Wrappers & Embeds, MCP, Deployment.

use crate::db;
use crate::web::{chat_panel, health_badge, layout, parse_form, shell, strip_html, FormData};
use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    response::{Html, Redirect},
};
use leptos::prelude::*;

// ---------------------------------------------------------------------------
// Small markdown renderer (escapes HTML first, then applies a safe subset)
// ---------------------------------------------------------------------------

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn inline_md(escaped: &str) -> String {
    // **bold** and `code` on already-escaped text.
    let mut out = String::new();
    let mut rest = escaped;
    while let Some(start) = rest.find("**") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("**") {
            Some(end) => {
                out.push_str("<b>");
                out.push_str(&after[..end]);
                out.push_str("</b>");
                rest = &after[end + 2..];
            }
            None => {
                out.push_str("**");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    let mut out2 = String::new();
    let mut rest2 = out.as_str();
    while let Some(start) = rest2.find('`') {
        out2.push_str(&rest2[..start]);
        let after = &rest2[start + 1..];
        match after.find('`') {
            Some(end) => {
                out2.push_str("<code>");
                out2.push_str(&after[..end]);
                out2.push_str("</code>");
                rest2 = &after[end + 1..];
            }
            None => {
                out2.push('`');
                rest2 = after;
            }
        }
    }
    out2.push_str(rest2);
    out2
}

pub fn md_to_html(md: &str) -> String {
    let mut html = String::new();
    let mut in_list = false;
    let mut para: Vec<String> = Vec::new();
    let flush_para = |html: &mut String, para: &mut Vec<String>| {
        if !para.is_empty() {
            html.push_str("<p>");
            html.push_str(&inline_md(&escape_html(&para.join(" "))));
            html.push_str("</p>");
            para.clear();
        }
    };
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with("### ") {
            flush_para(&mut html, &mut para);
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            html.push_str(&format!(
                "<h3>{}</h3>",
                inline_md(&escape_html(t.strip_prefix("### ").unwrap()))
            ));
        } else if t.starts_with("## ") {
            flush_para(&mut html, &mut para);
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            html.push_str(&format!(
                "<h2>{}</h2>",
                inline_md(&escape_html(t.strip_prefix("## ").unwrap()))
            ));
        } else if t.starts_with("# ") {
            flush_para(&mut html, &mut para);
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            html.push_str(&format!(
                "<h1>{}</h1>",
                inline_md(&escape_html(t.strip_prefix("# ").unwrap()))
            ));
        } else if t.starts_with("- ") || t.starts_with("* ") {
            flush_para(&mut html, &mut para);
            if !in_list {
                html.push_str("<ul>");
                in_list = true;
            }
            html.push_str(&format!(
                "<li>{}</li>",
                inline_md(&escape_html(t.strip_prefix("# ").unwrap()))
            ));
        } else if t.is_empty() {
            flush_para(&mut html, &mut para);
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
        } else {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            para.push(t.to_string());
        }
    }
    flush_para(&mut html, &mut para);
    if in_list {
        html.push_str("</ul>");
    }
    html
}

fn assign_checks(bots: &[db::Minimind], selected: &[String]) -> Vec<impl IntoView> {
    bots.iter()
        .map(|b| {
            let id = b.id.clone();
            let label = format!("{} ({})", b.name, b.family);
            if selected.iter().any(|s| s == &b.id) {
                view! { <label><input type="checkbox" name="assign" value={id} checked/> {label}</label> }.into_any()
            } else {
                view! { <label><input type="checkbox" name="assign" value={id}/> {label}</label> }.into_any()
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Spaces & pages
// ---------------------------------------------------------------------------

pub async fn spaces_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let spaces = db::list_spaces(&conn).unwrap_or_default();
    drop(conn);
    let cards: Vec<_> = spaces
        .iter()
        .map(|s| {
            let href = format!("/spaces/{}", s.id);
            view! {
                <div class="card" style="margin:0">
                    <a href={href}>{s.name.clone()}</a>
                    <p class="muted small">{s.description.clone()}</p>
                    <span class="badge">{format!("{} pages", s.page_count)}</span>
                    <span class="small muted">" · updated " {db::fmt_ts(s.updated_at)}</span>
                </div>
            }
        })
        .collect();
    let html = view! {
        <h1>"Spaces"</h1>
        <p class="muted">"A Space is a home for working documents. Miniminds draft pages into Spaces — after your review."</p>
        <div class="grid">{cards}</div>
        <div class="card mt">
            <h2 style="margin-top:0">"New Space"</h2>
            <form method="post" action="/form/spaces">
                <label>"Name"</label>
                <input type="text" name="name" required/>
                <label>"Description"</label>
                <input type="text" name="description"/>
                <div class="mt"><button type="submit">"Create Space"</button></div>
            </form>
        </div>
    }
    .to_html();
    Html(layout("Spaces", html))
}

pub async fn space_detail_page(State(st): State<AppState>, Path(id): Path<i64>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let space = db::get_space(&conn, id).ok().flatten();
    let pages = db::list_pages(&conn, id).unwrap_or_default();
    drop(conn);
    let html = match space {
        Some(s) => {
            let update = format!("/form/spaces/{}", s.id);
            let delete = format!("/form/spaces/{}/delete", s.id);
            let newpage = format!("/form/spaces/{}/pages", s.id);
            let page_cards: Vec<_> = pages
                .iter()
                .map(|p| {
                    let href = format!("/pages/{}", p.id);
                    view! {
                        <div class="card" style="margin:0">
                            <a href={href}>{p.title.clone()}</a>
                            <div class="small muted">"source: " {p.source.clone()} " · updated " {db::fmt_ts(p.updated_at)}</div>
                        </div>
                    }
                })
                .collect();
            view! {
                <h1>{s.name.clone()}</h1>
                <p class="muted">{s.description.clone()}</p>
                <h2>"Pages"</h2>
                <div class="grid">{page_cards}</div>
                <div class="card mt">
                    <h2 style="margin-top:0">"New page"</h2>
                    <form method="post" action={newpage}>
                        <label>"Title"</label>
                        <input type="text" name="title" required/>
                        <label>"Body (markdown)"</label>
                        <textarea name="body_md"></textarea>
                        <div class="mt"><button type="submit">"Create page"</button></div>
                    </form>
                </div>
                <div class="card">
                    <h2 style="margin-top:0">"Space settings"</h2>
                    <form method="post" action={update}>
                        <label>"Name"</label>
                        <input type="text" name="name" value={s.name.clone()} required/>
                        <label>"Description"</label>
                        <input type="text" name="description" value={s.description.clone()}/>
                        <div class="mt"><button type="submit">"Save Space"</button></div>
                    </form>
                    <form method="post" action={delete} class="mt">
                        <button type="submit" class="danger">"Delete Space (and its pages)"</button>
                    </form>
                </div>
            }
            .to_html()
        }
        None => view! { <h1>"Not found"</h1><div class="card"><p>"That Space does not exist."</p></div> }.to_html(),
    };
    Html(layout("Spaces", html))
}

pub async fn page_edit_page(State(st): State<AppState>, Path(id): Path<i64>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let pg = db::get_page(&conn, id).ok().flatten();
    drop(conn);
    let html = match pg {
        Some(p) => {
            let update = format!("/form/pages/{}", p.id);
            let delete = format!("/form/pages/{}/delete", p.id);
            let back = format!("/spaces/{}", p.space_id);
            let rendered = md_to_html(&p.body_md);
            view! {
                <h1>{p.title.clone()}</h1>
                <p class="small muted">"source: " {p.source.clone()} " · updated " {db::fmt_ts(p.updated_at)} " · " <a href={back}>"← back to Space"</a></p>
                <div class="card rendered" inner_html={rendered}></div>
                <div class="card">
                    <h2 style="margin-top:0">"Edit page"</h2>
                    <form method="post" action={update}>
                        <label>"Title"</label>
                        <input type="text" name="title" value={p.title.clone()} required/>
                        <label>"Body (markdown)"</label>
                        <textarea name="body_md" style="min-height:220px">{p.body_md.clone()}</textarea>
                        <div class="mt"><button type="submit" class="amber">"Save page"</button></div>
                    </form>
                    <form method="post" action={delete} class="mt">
                        <button type="submit" class="danger">"Delete page"</button>
                    </form>
                </div>
            }
            .to_html()
        }
        None => {
            view! { <h1>"Not found"</h1><div class="card"><p>"That page does not exist."</p></div> }
                .to_html()
        }
    };
    Html(layout("Spaces", html))
}

pub async fn form_space_create(State(st): State<AppState>, body: String) -> Redirect {
    let form = parse_form(&body);
    let input = db::SpaceInput {
        name: form.get("name"),
        description: form.get_opt("description"),
    };
    if !input.name.trim().is_empty() {
        let conn = st.db.lock().unwrap();
        let _ = db::create_space(&conn, &input);
    }
    Redirect::to("/spaces")
}

pub async fn form_space_update(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let input = db::SpaceInput {
        name: form.get("name"),
        description: form.get_opt("description"),
    };
    {
        let conn = st.db.lock().unwrap();
        let _ = db::update_space(&conn, id, &input);
    }
    Redirect::to(&format!("/spaces/{id}"))
}

pub async fn form_space_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = db::delete_space(&conn, id);
    Redirect::to("/spaces")
}

pub async fn form_page_create(
    State(st): State<AppState>,
    Path(space_id): Path<i64>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let input = db::PageInput {
        title: form.get("title"),
        body_md: form.get("body_md"),
    };
    if !input.title.trim().is_empty() {
        let conn = st.db.lock().unwrap();
        let _ = db::create_page(&conn, space_id, &input, "manual");
    }
    Redirect::to(&format!("/spaces/{space_id}"))
}

pub async fn form_page_update(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let input = db::PageInput {
        title: form.get("title"),
        body_md: form.get("body_md"),
    };
    {
        let conn = st.db.lock().unwrap();
        let _ = db::update_page(&conn, id, &input);
    }
    Redirect::to(&format!("/pages/{id}"))
}

pub async fn form_page_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let space_id = db::get_page(&conn, id).ok().flatten().map(|p| p.space_id);
    let _ = db::delete_page(&conn, id);
    match space_id {
        Some(sid) => Redirect::to(&format!("/spaces/{sid}")),
        None => Redirect::to("/spaces"),
    }
}

// ---------------------------------------------------------------------------
// Reviews
// ---------------------------------------------------------------------------

pub async fn reviews_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let reviews = db::list_reviews(&conn).unwrap_or_default();
    let spaces = db::list_spaces(&conn).unwrap_or_default();
    drop(conn);
    let space_name = |sid: i64| {
        spaces
            .iter()
            .find(|s| s.id == sid)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| format!("space #{sid}"))
    };
    let pending: Vec<_> = reviews
        .iter()
        .filter(|r| r.status == "pending")
        .map(|r| {
            let approve = format!("/form/reviews/{}/approve", r.id);
            let decline = format!("/form/reviews/{}/decline", r.id);
            view! {
                <div class="card">
                    <div class="row"><b>{r.title.clone()}</b><span class="badge amber">"pending review"</span></div>
                    <div class="small muted">"proposed by " {r.proposed_by.clone()} " → Space: " {space_name(r.space_id)} " · " {db::fmt_ts(r.created_at)}</div>
                    <pre class="md">{r.body_md.clone()}</pre>
                    <div class="row">
                        <form method="post" action={approve} class="inline"><button type="submit" class="amber">"Approve & save"</button></form>
                        <form method="post" action={decline} class="inline"><button type="submit" class="danger">"Decline"</button></form>
                    </div>
                </div>
            }
        })
        .collect();
    let history: Vec<_> = reviews
        .iter()
        .filter(|r| r.status != "pending")
        .map(|r| {
            let badge = if r.status == "approved" {
                "<span class=\"badge up\">approved</span>".to_string()
            } else {
                "<span class=\"badge down\">declined</span>".to_string()
            };
            view! {
                <tr>
                    <td>{r.title.clone()}</td>
                    <td>{r.proposed_by.clone()}</td>
                    <td>{space_name(r.space_id)}</td>
                    <td><span inner_html={badge}></span></td>
                    <td class="small muted">{r.decided_at.map(db::fmt_ts).unwrap_or_else(|| "—".to_string())}</td>
                </tr>
            }
        })
        .collect();
    let space_options: Vec<_> = spaces
        .iter()
        .map(|s| view! { <option value={s.id.to_string()}>{s.name.clone()}</option> })
        .collect();
    let pending_block = if pending.is_empty() {
        view! { <div class="card"><p style="margin:0">"No drafts waiting. When a Minimind proposes a page (chat: " <b>"draft: Title :: body"</b> "), it lands here first — nothing is saved without your approval."</p></div> }.into_any()
    } else {
        view! { <div>{pending}</div> }.into_any()
    };
    let html = view! {
        <h1>"Reviews — review before saving"</h1>
        {pending_block}
        <div class="card">
            <h2 style="margin-top:0">"Propose a draft manually"</h2>
            <form method="post" action="/form/reviews">
                <label>"Title"</label>
                <input type="text" name="title" required/>
                <label>"Body (markdown)"</label>
                <textarea name="body_md" required></textarea>
                <label>"Space"</label>
                <select name="space_id">{space_options}</select>
                <label>"Proposed by"</label>
                <input type="text" name="proposed_by" value="spark"/>
                <div class="mt"><button type="submit">"Propose draft"</button></div>
            </form>
        </div>
        <div class="card">
            <h2 style="margin-top:0">"History"</h2>
            <table>
                <tr><th>"Title"</th><th>"Proposed by"</th><th>"Space"</th><th>"Outcome"</th><th>"Decided"</th></tr>
                {history}
            </table>
        </div>
    }
    .to_html();
    Html(layout("Reviews", html))
}

fn review_input(form: &FormData) -> db::ReviewInput {
    db::ReviewInput {
        title: form.get("title"),
        body_md: form.get("body_md"),
        space_id: form.get("space_id").parse().unwrap_or(0),
        proposed_by: form.get_opt("proposed_by"),
    }
}

pub async fn form_review_create(State(st): State<AppState>, body: String) -> Redirect {
    let form = parse_form(&body);
    let input = review_input(&form);
    if !input.title.trim().is_empty() && input.space_id > 0 {
        let conn = st.db.lock().unwrap();
        let _ = db::create_review(&conn, &input);
    }
    Redirect::to("/reviews")
}

pub async fn form_review_approve(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = db::approve_review(&conn, id);
    Redirect::to("/reviews")
}

pub async fn form_review_decline(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = db::decline_review(&conn, id);
    Redirect::to("/reviews")
}

// ---------------------------------------------------------------------------
// Custom app connectors
// ---------------------------------------------------------------------------

const CONNECTOR_KINDS: &[&str] = &["fastapi_wrapper", "mcp_server", "rest_api", "iframe_embed"];

fn kind_options(current: &str) -> Vec<impl IntoView> {
    CONNECTOR_KINDS
        .iter()
        .map(|k| {
            if *k == current {
                view! { <option value={k.to_string()} selected>{k.to_string()}</option> }.into_any()
            } else {
                view! { <option value={k.to_string()}>{k.to_string()}</option> }.into_any()
            }
        })
        .collect()
}

pub async fn connectors_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let connectors = db::list_connectors(&conn).unwrap_or_default();
    let bots = db::list_miniminds(&conn).unwrap_or_default();
    drop(conn);
    let rows: Vec<_> = connectors
        .iter()
        .map(|c| {
            let edit = format!("/connectors/{}", c.id);
            let check = format!("/form/connectors/{}/check", c.id);
            let assigned = if c.minimind_ids.is_empty() {
                "—".to_string()
            } else {
                c.minimind_ids.join(", ")
            };
            let last = c
                .last_checked
                .map(db::fmt_ts)
                .unwrap_or_else(|| "never".to_string());
            view! {
                <tr>
                    <td><a href={edit}>{c.name.clone()}</a><div class="small muted">{c.base_url.clone()}</div></td>
                    <td>{c.kind.clone()}</td>
                    <td><span inner_html={health_badge(&c.health_status)}></span><div class="small muted">"checked: " {last}</div></td>
                    <td class="small">{assigned}</td>
                    <td>{if c.enabled { "enabled" } else { "disabled" }}</td>
                    <td><form method="post" action={check} class="inline"><button type="submit" class="ghost">"Check"</button></form></td>
                </tr>
            }
        })
        .collect();
    let checks = assign_checks(&bots, &[]);
    let html = view! {
        <h1>"Custom App Connectors"</h1>
        <p class="muted">"Connect your own apps to the Miniminds. A connector is a FastAPI wrapper, an MCP server, a REST API, or an iFrame embed. The core pings its health endpoint when you press Check; auth is referenced by environment-variable NAME only — secret values are never stored here."</p>
        <div class="card">
            <table>
                <tr><th>"Connector"</th><th>"Type"</th><th>"Health"</th><th>"Assigned Miniminds"</th><th>"State"</th><th></th></tr>
                {rows}
            </table>
        </div>
        <div class="card">
            <h2 style="margin-top:0">"Add a connector"</h2>
            <form method="post" action="/form/connectors">
                <label>"Name"</label>
                <input type="text" name="name" required/>
                <label>"Type"</label>
                <select name="kind">{kind_options("rest_api")}</select>
                <label>"Base URL"</label>
                <input type="url" name="base_url" placeholder="http://127.0.0.1:8091" required/>
                <label>"Health-check path"</label>
                <input type="text" name="health_path" value="/health"/>
                <label>"Auth env var NAME (optional — name only, never the value)"</label>
                <input type="text" name="auth_env_name" placeholder="e.g. MY_APP_API_KEY"/>
                <label>"Assign to Miniminds"</label>
                <div class="checks">{checks}</div>
                <label><input type="checkbox" name="enabled" checked style="width:auto"/> " Enabled"</label>
                <div class="mt"><button type="submit" class="amber">"Add connector"</button></div>
            </form>
        </div>
    }
    .to_html();
    Html(layout("Connectors", html))
}

pub async fn connector_edit_page(State(st): State<AppState>, Path(id): Path<i64>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let connector = db::get_connector(&conn, id).ok().flatten();
    let bots = db::list_miniminds(&conn).unwrap_or_default();
    drop(conn);
    let html = match connector {
        Some(c) => {
            let update = format!("/form/connectors/{}", c.id);
            let delete = format!("/form/connectors/{}/delete", c.id);
            let check = format!("/form/connectors/{}/check", c.id);
            let checks = assign_checks(&bots, &c.minimind_ids);
            let enabled_box = if c.enabled {
                view! { <input type="checkbox" name="enabled" checked style="width:auto"/> }.into_any()
            } else {
                view! { <input type="checkbox" name="enabled" style="width:auto"/> }.into_any()
            };
            let last = c.last_checked.map(db::fmt_ts).unwrap_or_else(|| "never".to_string());
            let err_line = if c.last_error.is_empty() {
                String::new()
            } else {
                format!("Last error: {}", c.last_error)
            };
            view! {
                <h1>"Edit connector"</h1>
                <div class="card">
                    <p>"Health: " <span inner_html={health_badge(&c.health_status)}></span> " · last checked: " {last}</p>
                    <p class="small" style="color:var(--red)">{err_line}</p>
                    <form method="post" action={check} class="mb"><button type="submit">"Run health check now"</button></form>
                    <form method="post" action={update}>
                        <label>"Name"</label>
                        <input type="text" name="name" value={c.name.clone()} required/>
                        <label>"Type"</label>
                        <select name="kind">{kind_options(&c.kind)}</select>
                        <label>"Base URL"</label>
                        <input type="url" name="base_url" value={c.base_url.clone()} required/>
                        <label>"Health-check path"</label>
                        <input type="text" name="health_path" value={c.health_path.clone()}/>
                        <label>"Auth env var NAME"</label>
                        <input type="text" name="auth_env_name" value={c.auth_env_name.clone()}/>
                        <label>"Assign to Miniminds"</label>
                        <div class="checks">{checks}</div>
                        <label>{enabled_box} " Enabled"</label>
                        <div class="mt"><button type="submit" class="amber">"Save connector"</button></div>
                    </form>
                    <form method="post" action={delete} class="mt">
                        <button type="submit" class="danger">"Delete connector"</button>
                    </form>
                </div>
            }
            .to_html()
        }
        None => view! { <h1>"Not found"</h1><div class="card"><p>"That connector does not exist."</p></div> }.to_html(),
    };
    Html(layout("Connectors", html))
}

fn connector_input(form: &FormData) -> db::ConnectorInput {
    db::ConnectorInput {
        name: form.get("name"),
        kind: form.get("kind"),
        base_url: form.get("base_url"),
        health_path: form.get_opt("health_path"),
        auth_env_name: form.get_opt("auth_env_name"),
        enabled: Some(form.has("enabled")),
        minimind_ids: Some(form.all("assign")),
    }
}

pub async fn form_connector_create(State(st): State<AppState>, body: String) -> Redirect {
    let form = parse_form(&body);
    let input = connector_input(&form);
    if !input.name.trim().is_empty() && !input.base_url.trim().is_empty() {
        let conn = st.db.lock().unwrap();
        let _ = db::create_connector(&conn, &input);
    }
    Redirect::to("/connectors")
}

pub async fn form_connector_update(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let input = connector_input(&form);
    {
        let conn = st.db.lock().unwrap();
        let _ = db::update_connector(&conn, id, &input);
    }
    Redirect::to(&format!("/connectors/{id}"))
}

pub async fn form_connector_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = db::delete_connector(&conn, id);
    Redirect::to("/connectors")
}

pub async fn form_connector_check(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let _ = crate::run_health_check(&st, id);
    Redirect::to("/connectors")
}

pub async fn form_connector_toggle(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    {
        let conn = st.db.lock().unwrap();
        let _ = db::toggle_connector(&conn, id);
    }
    Redirect::to("/embeds")
}

// ---------------------------------------------------------------------------
// Wrappers & Embeds
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
pub struct ShowQuery {
    pub show: Option<i64>,
}

pub async fn embeds_page(State(st): State<AppState>, Query(q): Query<ShowQuery>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let strip = strip_html(&conn);
    let chat = chat_panel(&conn);
    let embeds = db::list_embeds(&conn).unwrap_or_default();
    let connectors = db::list_connectors(&conn).unwrap_or_default();
    let stats = db::deployment_stats(&conn).ok();
    drop(conn);
    let selected = q
        .show
        .and_then(|id| embeds.iter().find(|e| e.id == id).cloned())
        .or_else(|| embeds.first().cloned());

    let meter_card = match &stats {
        Some(s) => {
            let meter_pct = (s.native_estimate_gb / s.ram_floor_gb * 100.0).min(100.0);
            let meter_style = format!("width:{:.1}%", meter_pct);
            let meter_line = format!(
                "Native core estimate: {:.2} GB of the {:.0} GB floor ({:.1}%) — binary {:.1} MB + 256 MB runtime allowance. Everything below this card — wrappers and embeds — runs in its own process and is excluded from the budget. That is the anti-bloat rule working.",
                s.native_estimate_gb, s.ram_floor_gb, meter_pct, s.binary_mb
            );
            view! {
                <div class="card">
                    <h2 style="margin-top:0">"Bloat meter — native core vs the 10 GB floor"</h2>
                    <div class="meter"><i style={meter_style}></i></div>
                    <p class="muted small">{meter_line}</p>
                </div>
            }
            .into_any()
        }
        None => view! { <span></span> }.into_any(),
    };

    let conn_rows: Vec<_> = connectors
        .iter()
        .map(|c| {
            let edit = format!("/connectors/{}", c.id);
            let check = format!("/form/connectors/{}/check", c.id);
            let toggle = format!("/form/connectors/{}/toggle", c.id);
            let dot_cls = match c.health_status.as_str() {
                "up" => "dot up",
                "down" => "dot down",
                _ => "dot unknown",
            };
            let toggle_label = if c.enabled { "Disable" } else { "Enable" };
            view! {
                <tr>
                    <td><a href={edit}>{c.name.clone()}</a></td>
                    <td>{c.kind.clone()}</td>
                    <td class="small">{c.base_url.clone()}</td>
                    <td><span class={dot_cls}></span> " " {c.health_status.clone()}</td>
                    <td>{if c.enabled { "enabled" } else { "disabled" }}</td>
                    <td>
                        <span class="row">
                            <form method="post" action={check} class="inline"><button type="submit" class="ghost">"Check"</button></form>
                            <form method="post" action={toggle} class="inline"><button type="submit" class="ghost">{toggle_label}</button></form>
                        </span>
                    </td>
                </tr>
            }
        })
        .collect();

    let viewer = match &selected {
        Some(e) => {
            let url = e.url.clone();
            view! {
                <div class="card">
                    <h2 style="margin-top:0">{e.name.clone()}</h2>
                    <p class="small muted">"Embedded from " {url.clone()} " — the app inside the frame is a separate service; it updates without touching this core."</p>
                    <iframe class="embed" src={url} title={e.name.clone()}></iframe>
                </div>
            }
            .into_any()
        }
        None => {
            view! { <div class="card"><p>"No embeds registered yet — add one below."</p></div> }
                .into_any()
        }
    };

    let rows: Vec<_> = embeds
        .iter()
        .map(|e| {
            let show = format!("/embeds?show={}", e.id);
            let edit = format!("/embeds/{}", e.id);
            let health = e
                .connector_id
                .and_then(|cid| connectors.iter().find(|c| c.id == cid))
                .map(|c| health_badge(&c.health_status))
                .unwrap_or_else(|| "<span class=\"badge off\">no connector</span>".to_string());
            view! {
                <tr>
                    <td><a href={show}>{e.name.clone()}</a></td>
                    <td class="small">{e.url.clone()}</td>
                    <td>{e.kind.clone()}</td>
                    <td><span inner_html={health}></span></td>
                    <td><a href={edit}>"edit"</a></td>
                </tr>
            }
        })
        .collect();

    let conn_options: Vec<_> =
        std::iter::once(view! { <option value="">"— none —"</option> }.into_any())
            .chain(connectors.iter().map(|c| {
                view! { <option value={c.id.to_string()}>{c.name.clone()}</option> }.into_any()
            }))
            .collect();

    let right = view! {
        <div>
            {meter_card}
            <div class="card">
                <h2 style="margin-top:0">"Connectors"</h2>
                <p class="muted small">"Custom apps connected to the Miniminds — FastAPI wrappers, MCP servers, REST APIs, iFrame embeds. Full registry, assignments and auth settings live on the " <a href="/connectors">"Connectors"</a> " page."</p>
                <table>
                    <tr><th>"Name"</th><th>"Type"</th><th>"URL"</th><th>"Health"</th><th>"State"</th><th></th></tr>
                    {conn_rows}
                </table>
            </div>
            {viewer}
            <div class="card">
                <h2 style="margin-top:0">"Embed registry"</h2>
                <table>
                    <tr><th>"Name"</th><th>"URL"</th><th>"Kind"</th><th>"Connector health"</th><th></th></tr>
                    {rows}
                </table>
            </div>
            <div class="card">
                <h2 style="margin-top:0">"Register an embed"</h2>
                <form method="post" action="/form/embeds">
                    <label>"Name"</label>
                    <input type="text" name="name" required/>
                    <label>"URL (the app UI to embed)"</label>
                    <input type="url" name="url" placeholder="http://127.0.0.1:8091/" required/>
                    <label>"Kind"</label>
                    <input type="text" name="kind" value="app"/>
                    <label>"Linked connector (optional)"</label>
                    <select name="connector_id">{conn_options}</select>
                    <div class="mt"><button type="submit" class="amber">"Register embed"</button></div>
                </form>
            </div>
        </div>
    }
    .to_html();
    shell("Wrappers & Embeds", strip, chat, right)
}

pub async fn embed_edit_page(State(st): State<AppState>, Path(id): Path<i64>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let embeds = db::list_embeds(&conn).unwrap_or_default();
    let connectors = db::list_connectors(&conn).unwrap_or_default();
    drop(conn);
    let target = embeds.into_iter().find(|e| e.id == id);
    let html = match target {
        Some(e) => {
            let update = format!("/form/embeds/{}", e.id);
            let delete = format!("/form/embeds/{}/delete", e.id);
            let conn_options: Vec<_> = std::iter::once(view! { <option value="">"— none —"</option> }.into_any())
                .chain(connectors.iter().map(|c| {
                    if Some(c.id) == e.connector_id {
                        view! { <option value={c.id.to_string()} selected>{c.name.clone()}</option> }.into_any()
                    } else {
                        view! { <option value={c.id.to_string()}>{c.name.clone()}</option> }.into_any()
                    }
                }))
                .collect();
            view! {
                <h1>"Edit embed"</h1>
                <div class="card">
                    <form method="post" action={update}>
                        <label>"Name"</label>
                        <input type="text" name="name" value={e.name.clone()} required/>
                        <label>"URL"</label>
                        <input type="url" name="url" value={e.url.clone()} required/>
                        <label>"Kind"</label>
                        <input type="text" name="kind" value={e.kind.clone()}/>
                        <label>"Linked connector"</label>
                        <select name="connector_id">{conn_options}</select>
                        <div class="mt"><button type="submit" class="amber">"Save embed"</button></div>
                    </form>
                    <form method="post" action={delete} class="mt">
                        <button type="submit" class="danger">"Delete embed"</button>
                    </form>
                </div>
            }
            .to_html()
        }
        None => view! { <h1>"Not found"</h1><div class="card"><p>"That embed does not exist."</p></div> }.to_html(),
    };
    Html(layout("Wrappers & Embeds", html))
}

fn embed_input(form: &FormData) -> db::EmbedInput {
    db::EmbedInput {
        name: form.get("name"),
        url: form.get("url"),
        kind: form.get_opt("kind"),
        connector_id: form.get("connector_id").parse().ok(),
    }
}

pub async fn form_embed_create(State(st): State<AppState>, body: String) -> Redirect {
    let form = parse_form(&body);
    let input = embed_input(&form);
    if !input.name.trim().is_empty() && !input.url.trim().is_empty() {
        let conn = st.db.lock().unwrap();
        let _ = db::create_embed(&conn, &input);
    }
    Redirect::to("/embeds")
}

pub async fn form_embed_update(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let input = embed_input(&form);
    {
        let conn = st.db.lock().unwrap();
        let _ = db::update_embed(&conn, id, &input);
    }
    Redirect::to("/embeds")
}

pub async fn form_embed_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = db::delete_embed(&conn, id);
    Redirect::to("/embeds")
}

// ---------------------------------------------------------------------------
// MCP connections
// ---------------------------------------------------------------------------

pub async fn mcp_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let mcps = db::list_mcp(&conn).unwrap_or_default();
    let bots = db::list_miniminds(&conn).unwrap_or_default();
    drop(conn);
    let rows: Vec<_> = mcps
        .iter()
        .map(|m| {
            let edit = format!("/mcp/{}", m.id);
            let assigned = if m.minimind_ids.is_empty() {
                "—".to_string()
            } else {
                m.minimind_ids.join(", ")
            };
            view! {
                <tr>
                    <td><a href={edit}>{m.name.clone()}</a></td>
                    <td>{m.transport.clone()}</td>
                    <td class="small">{m.command_or_url.clone()}</td>
                    <td class="small">{assigned}</td>
                    <td>{if m.enabled { "enabled" } else { "disabled" }}</td>
                </tr>
            }
        })
        .collect();
    let checks = assign_checks(&bots, &[]);
    let html = view! {
        <h1>"MCP connections"</h1>
        <p class="muted">"Give a Minimind tools from any MCP server. Read-only tools run on their own; anything else should pause for your approval in chat. Register the server here, then assign it to the Miniminds that may use it."</p>
        <div class="card">
            <table>
                <tr><th>"Name"</th><th>"Transport"</th><th>"Command / URL"</th><th>"Assigned to"</th><th>"State"</th></tr>
                {rows}
            </table>
        </div>
        <div class="card">
            <h2 style="margin-top:0">"Add an MCP connection"</h2>
            <form method="post" action="/form/mcp">
                <label>"Name"</label>
                <input type="text" name="name" required/>
                <label>"Transport"</label>
                <select name="transport">
                    <option value="stdio">"stdio"</option>
                    <option value="http">"http"</option>
                </select>
                <label>"Command (stdio) or URL (http)"</label>
                <input type="text" name="command_or_url" placeholder="npx -y my-mcp-server  |  http://127.0.0.1:9000/mcp" required/>
                <label>"Assign to Miniminds"</label>
                <div class="checks">{checks}</div>
                <label><input type="checkbox" name="enabled" checked style="width:auto"/> " Enabled"</label>
                <div class="mt"><button type="submit" class="amber">"Add MCP connection"</button></div>
            </form>
        </div>
    }
    .to_html();
    Html(layout("MCP", html))
}

pub async fn mcp_edit_page(State(st): State<AppState>, Path(id): Path<i64>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let mcps = db::list_mcp(&conn).unwrap_or_default();
    let bots = db::list_miniminds(&conn).unwrap_or_default();
    drop(conn);
    let target = mcps.into_iter().find(|m| m.id == id);
    let html = match target {
        Some(m) => {
            let update = format!("/form/mcp/{}", m.id);
            let delete = format!("/form/mcp/{}/delete", m.id);
            let checks = assign_checks(&bots, &m.minimind_ids);
            let enabled_box = if m.enabled {
                view! { <input type="checkbox" name="enabled" checked style="width:auto"/> }.into_any()
            } else {
                view! { <input type="checkbox" name="enabled" style="width:auto"/> }.into_any()
            };
            let transport_opts = ["stdio", "http"].iter().map(|t| {
                if *t == m.transport {
                    view! { <option value={t.to_string()} selected>{t.to_string()}</option> }.into_any()
                } else {
                    view! { <option value={t.to_string()}>{t.to_string()}</option> }.into_any()
                }
            }).collect::<Vec<_>>();
            view! {
                <h1>"Edit MCP connection"</h1>
                <div class="card">
                    <form method="post" action={update}>
                        <label>"Name"</label>
                        <input type="text" name="name" value={m.name.clone()} required/>
                        <label>"Transport"</label>
                        <select name="transport">{transport_opts}</select>
                        <label>"Command / URL"</label>
                        <input type="text" name="command_or_url" value={m.command_or_url.clone()} required/>
                        <label>"Assign to Miniminds"</label>
                        <div class="checks">{checks}</div>
                        <label>{enabled_box} " Enabled"</label>
                        <div class="mt"><button type="submit" class="amber">"Save MCP connection"</button></div>
                    </form>
                    <form method="post" action={delete} class="mt">
                        <button type="submit" class="danger">"Delete MCP connection"</button>
                    </form>
                </div>
            }
            .to_html()
        }
        None => view! { <h1>"Not found"</h1><div class="card"><p>"That MCP connection does not exist."</p></div> }.to_html(),
    };
    Html(layout("MCP", html))
}

fn mcp_input(form: &FormData) -> db::McpInput {
    db::McpInput {
        name: form.get("name"),
        transport: form.get("transport"),
        command_or_url: form.get("command_or_url"),
        enabled: Some(form.has("enabled")),
        minimind_ids: Some(form.all("assign")),
    }
}

pub async fn form_mcp_create(State(st): State<AppState>, body: String) -> Redirect {
    let form = parse_form(&body);
    let input = mcp_input(&form);
    if !input.name.trim().is_empty() {
        let conn = st.db.lock().unwrap();
        let _ = db::create_mcp(&conn, &input);
    }
    Redirect::to("/mcp")
}

pub async fn form_mcp_update(
    State(st): State<AppState>,
    Path(id): Path<i64>,
    body: String,
) -> Redirect {
    let form = parse_form(&body);
    let input = mcp_input(&form);
    {
        let conn = st.db.lock().unwrap();
        let _ = db::update_mcp(&conn, id, &input);
    }
    Redirect::to(&format!("/mcp/{id}"))
}

pub async fn form_mcp_delete(State(st): State<AppState>, Path(id): Path<i64>) -> Redirect {
    let conn = st.db.lock().unwrap();
    let _ = db::delete_mcp(&conn, id);
    Redirect::to("/mcp")
}

// ---------------------------------------------------------------------------
// Deployment
// ---------------------------------------------------------------------------

pub async fn deployment_page(State(st): State<AppState>) -> Html<String> {
    let conn = st.db.lock().unwrap();
    let strip = strip_html(&conn);
    let chat = chat_panel(&conn);
    let stats = db::deployment_stats(&conn).ok();
    let bots = db::list_miniminds(&conn).unwrap_or_default();
    let connectors = db::list_connectors(&conn).unwrap_or_default();
    drop(conn);
    let html = match stats {
        Some(s) => {
            let fleet: Vec<_> = bots
                .iter()
                .map(|b| {
                    view! {
                        <tr>
                            <td>{b.name.clone()}</td>
                            <td>{b.family.clone()}</td>
                            <td>{b.harness.clone()}</td>
                            <td>{if b.enabled { "enabled" } else { "disabled" }}</td>
                        </tr>
                    }
                })
                .collect();
            let conn_rows: Vec<_> = connectors
                .iter()
                .map(|c| {
                    view! {
                        <tr>
                            <td>{c.name.clone()}</td>
                            <td>{c.kind.clone()}</td>
                            <td>{c.base_url.clone()}</td>
                            <td><span inner_html={health_badge(&c.health_status)}></span></td>
                        </tr>
                    }
                })
                .collect();
            view! {
                <h1>"Deployment"</h1>
                <div class="kpis">
                    <div class="kpi"><div class="n">{s.tasks_today.to_string()}</div><div class="l">"Tasks today"</div></div>
                    <div class="kpi"><div class="n">{format!("{}/{}", s.miniminds_enabled, s.miniminds_total)}</div><div class="l">"Miniminds enabled"</div></div>
                    <div class="kpi"><div class="n">{s.reviews_pending.to_string()}</div><div class="l">"Reviews pending"</div></div>
                    <div class="kpi"><div class="n">{format!("{}/{}", s.connectors_up, s.connectors_total)}</div><div class="l">"Connectors up"</div></div>
                    <div class="kpi"><div class="n">{s.pages.to_string()}</div><div class="l">"Pages"</div></div>
                    <div class="kpi"><div class="n">{s.messages_today.to_string()}</div><div class="l">"Messages today"</div></div>
                </div>
                <div class="card mt">
                    <p style="margin:0" class="muted small">"The full bloat meter lives in " <a href="/embeds">"Wrappers & Embeds"</a> " — the native core stays lean, and wrappers/embeds sit outside its budget. Tasks today is a counter here, by design."</p>
                </div>
                <div class="card">
                    <h2 style="margin-top:0">"Fleet — Miniminds"</h2>
                    <table>
                        <tr><th>"Name"</th><th>"Family"</th><th>"Harness"</th><th>"State"</th></tr>
                        {fleet}
                    </table>
                </div>
                <div class="card">
                    <h2 style="margin-top:0">"Fleet — connectors (outside the core budget)"</h2>
                    <table>
                        <tr><th>"Name"</th><th>"Type"</th><th>"Base URL"</th><th>"Health"</th></tr>
                        {conn_rows}
                    </table>
                </div>
            }
            .to_html()
        }
        None => view! { <h1>"Deployment"</h1><div class="card"><p>"Stats unavailable."</p></div> }
            .to_html(),
    };
    shell("Deployment", strip, chat, html)
}
