//! End-to-end integration tests: real HTTP against a real server instance
//! backed by a fresh in-memory SQLite database, for every test.

use serde_json::{json, Value};
use std::sync::mpsc;

/// Start a fresh server on an ephemeral port; return its base URL.
fn start() -> String {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let state = miniminds::make_state(
                ":memory:",
                miniminds::Config {
                    model_api_url: None,
                    model_name: "test-model".to_string(),
                },
            )
            .unwrap();
            let app = miniminds::build_router(state);
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            tx.send(addr).unwrap();
            axum::serve(listener, app).await.unwrap();
        });
    });
    let addr = rx.recv().unwrap();
    format!("http://{addr}")
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build()
}

/// GET returning (status, body string) without treating 4xx as an exception.
fn get(base: &str, path: &str) -> (u16, String) {
    match agent().get(&format!("{base}{path}")).call() {
        Ok(r) => {
            let s = r.status();
            (s, r.into_string().unwrap_or_default())
        }
        Err(ureq::Error::Status(code, r)) => (code, r.into_string().unwrap_or_default()),
        Err(e) => panic!("GET {path} transport error: {e}"),
    }
}

fn get_json(base: &str, path: &str) -> (u16, Value) {
    let (s, body) = get(base, path);
    (s, serde_json::from_str(&body).unwrap_or(Value::Null))
}

fn send_json(base: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
    let url = format!("{base}{path}");
    let req = match method {
        "POST" => agent().post(&url),
        "PUT" => agent().put(&url),
        "DELETE" => agent().delete(&url),
        _ => panic!("bad method"),
    };
    let result = if method == "DELETE" {
        req.call()
    } else {
        req.send_json(body)
    };
    match result {
        Ok(r) => {
            let s = r.status();
            let text = r.into_string().unwrap_or_default();
            (s, serde_json::from_str(&text).unwrap_or(Value::Null))
        }
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            (code, serde_json::from_str(&text).unwrap_or(Value::Null))
        }
        Err(e) => panic!("{method} {path} transport error: {e}"),
    }
}

#[test]
fn health_endpoint_ok() {
    let base = start();
    let (status, body) = get_json(&base, "/api/health");
    assert_eq!(status, 200);
    assert_eq!(body["status"], "ok");
}

#[test]
fn seeded_miniminds_present() {
    let base = start();
    let (status, body) = get_json(&base, "/api/miniminds");
    assert_eq!(status, 200);
    let arr = body.as_array().unwrap();
    assert_eq!(arr.len(), 10, "expected 5 named + 5 placeholder Miniminds");
    let ids: Vec<&str> = arr.iter().filter_map(|m| m["id"].as_str()).collect();
    for expected in [
        "mf-mm-cassey",
        "mf-mm-thadeus",
        "mf-mm-johnella",
        "mf-mm-ezra",
        "mf-mm-nazh",
    ] {
        assert!(ids.contains(&expected), "missing seed {expected}");
    }
    let cassey = arr.iter().find(|m| m["id"] == "mf-mm-cassey").unwrap();
    assert_eq!(cassey["harness"], "LangGraph");
    assert_eq!(cassey["enabled"], true);
}

#[test]
fn minimind_crud_cycle() {
    let base = start();
    let (status, created) = send_json(
        &base,
        "POST",
        "/api/miniminds",
        json!({"name":"mf-mm-testbot","family":"testing","role":"Tester","instructions":"Test things.","harness":"n8n","enabled":true}),
    );
    assert_eq!(status, 201);
    assert_eq!(created["id"], "mf-mm-testbot");

    let (status, fetched) = get_json(&base, "/api/miniminds/mf-mm-testbot");
    assert_eq!(status, 200);
    assert_eq!(fetched["role"], "Tester");

    let (status, updated) = send_json(
        &base,
        "PUT",
        "/api/miniminds/mf-mm-testbot",
        json!({"name":"mf-mm-testbot","family":"testing","role":"Senior Tester","instructions":"Test harder.","harness":"LangGraph","enabled":false}),
    );
    assert_eq!(status, 200);
    assert_eq!(updated["role"], "Senior Tester");
    assert_eq!(updated["enabled"], false);

    let (status, _) = send_json(&base, "DELETE", "/api/miniminds/mf-mm-testbot", json!(null));
    assert_eq!(status, 200);
    let (status, _) = get_json(&base, "/api/miniminds/mf-mm-testbot");
    assert_eq!(status, 404);
}

#[test]
fn spaces_and_pages_crud() {
    let base = start();
    let (status, space) = send_json(
        &base,
        "POST",
        "/api/spaces",
        json!({"name":"Research","description":"deep work"}),
    );
    assert_eq!(status, 201);
    let sid = space["id"].as_i64().unwrap();

    let (status, page) = send_json(
        &base,
        "POST",
        &format!("/api/spaces/{sid}/pages"),
        json!({"title":"Notes","body_md":"# Notes\n\nhello"}),
    );
    assert_eq!(status, 201);
    let pid = page["id"].as_i64().unwrap();
    assert_eq!(page["source"], "manual");

    let (status, updated) = send_json(
        &base,
        "PUT",
        &format!("/api/pages/{pid}"),
        json!({"title":"Notes v2","body_md":"# Notes\n\nupdated"}),
    );
    assert_eq!(status, 200);
    assert_eq!(updated["title"], "Notes v2");

    let (status, pages) = get_json(&base, &format!("/api/spaces/{sid}/pages"));
    assert_eq!(status, 200);
    assert_eq!(pages.as_array().unwrap().len(), 1);

    let (status, _) = send_json(&base, "DELETE", &format!("/api/pages/{pid}"), json!(null));
    assert_eq!(status, 200);
    let (status, _) = get_json(&base, &format!("/api/pages/{pid}"));
    assert_eq!(status, 404);
}

#[test]
fn chat_routes_seo_to_cassey_with_visible_decision() {
    let base = start();
    let (status, reply) = send_json(
        &base,
        "POST",
        "/api/chat",
        json!({"content":"Please help with SEO — audit my site and check my meta title for Google ranking"}),
    );
    assert_eq!(status, 200);
    assert_eq!(reply["decision"]["chosen"], "mf-mm-cassey");
    assert_eq!(reply["assistant_message"]["minimind_id"], "mf-mm-cassey");
    let text = reply["assistant_message"]["content"].as_str().unwrap();
    assert!(
        text.contains("Offline stub"),
        "unconfigured model must be an honestly labelled stub, got: {text}"
    );
    let p = reply["decision"]["scores"]["mf-mm-cassey"]
        .as_f64()
        .unwrap();
    assert!(p > 0.4, "cassey probability should lead, got {p}");

    let (status, last) = get_json(&base, "/api/decisions/last");
    assert_eq!(status, 200);
    assert_eq!(last["chosen"], "mf-mm-cassey");
}

#[test]
fn review_approve_creates_page_and_decline_discards() {
    let base = start();
    // Seed space exists ("Getting Started"); find its id.
    let (_, spaces) = get_json(&base, "/api/spaces");
    let sid = spaces[0]["id"].as_i64().unwrap();

    // Approve path — proposed via the chat draft: command.
    let (status, reply) = send_json(
        &base,
        "POST",
        "/api/chat",
        json!({"content":"draft: SEO Checklist :: # SEO Checklist\n\n- Check titles\n- Check headings"}),
    );
    assert_eq!(status, 200);
    assert!(reply["assistant_message"]["content"]
        .as_str()
        .unwrap()
        .contains("waiting in Reviews"));

    let (_, reviews) = get_json(&base, "/api/reviews");
    let pending = reviews
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["status"] == "pending" && r["title"] == "SEO Checklist")
        .expect("pending review should exist")
        .clone();
    let rid = pending["id"].as_i64().unwrap();

    let (status, approved) = send_json(
        &base,
        "POST",
        &format!("/api/reviews/{rid}/approve"),
        json!(null),
    );
    assert_eq!(status, 200);
    assert_eq!(approved["page"]["title"], "SEO Checklist");
    assert_eq!(approved["page"]["source"], "review");

    let (_, pages) = get_json(&base, &format!("/api/spaces/{sid}/pages"));
    assert!(pages
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["title"] == "SEO Checklist"));

    // Decline path — proposed via the API.
    let (status, review) = send_json(
        &base,
        "POST",
        "/api/reviews",
        json!({"title":"Junk Draft","body_md":"nope","space_id":sid,"proposed_by":"mf-mm-cassey"}),
    );
    assert_eq!(status, 201);
    let rid2 = review["id"].as_i64().unwrap();
    let (status, _) = send_json(
        &base,
        "POST",
        &format!("/api/reviews/{rid2}/decline"),
        json!(null),
    );
    assert_eq!(status, 200);
    let (_, pages) = get_json(&base, &format!("/api/spaces/{sid}/pages"));
    assert!(!pages
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["title"] == "Junk Draft"));
    // Second decision on the same review must fail (no longer pending).
    let (status, _) = send_json(
        &base,
        "POST",
        &format!("/api/reviews/{rid2}/decline"),
        json!(null),
    );
    assert_eq!(status, 404);
}

#[test]
fn connector_crud_and_health_check_up_and_down() {
    let base = start();
    // "up": point a connector at this very server's health endpoint.
    let (status, c) = send_json(
        &base,
        "POST",
        "/api/connectors",
        json!({"name":"Self Health","kind":"rest_api","base_url":base,"health_path":"/api/health","auth_env_name":"","enabled":true,"minimind_ids":["mf-mm-cassey"]}),
    );
    assert_eq!(status, 201);
    let cid = c["id"].as_i64().unwrap();
    assert_eq!(c["health_status"], "unknown");
    assert_eq!(c["minimind_ids"][0], "mf-mm-cassey");

    let (status, checked) = send_json(
        &base,
        "POST",
        &format!("/api/connectors/{cid}/check"),
        json!(null),
    );
    assert_eq!(status, 200);
    assert_eq!(checked["health_status"], "up");
    assert!(checked["last_checked"].as_i64().unwrap() > 0);

    // "down": closed port.
    let (status, c2) = send_json(
        &base,
        "POST",
        "/api/connectors",
        json!({"name":"Dead App","kind":"rest_api","base_url":"http://127.0.0.1:9","health_path":"/health","enabled":true,"minimind_ids":[]}),
    );
    assert_eq!(status, 201);
    let cid2 = c2["id"].as_i64().unwrap();
    let (status, checked2) = send_json(
        &base,
        "POST",
        &format!("/api/connectors/{cid2}/check"),
        json!(null),
    );
    assert_eq!(status, 200);
    assert_eq!(checked2["health_status"], "down");
    assert!(!checked2["last_error"].as_str().unwrap().is_empty());

    // Seeded example wrapper connector exists and is assigned to Cassey.
    let (_, all) = get_json(&base, "/api/connectors");
    let seeded = all
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Example FastAPI Wrapper")
        .expect("seeded example connector")
        .clone();
    assert_eq!(seeded["kind"], "fastapi_wrapper");
    assert_eq!(seeded["minimind_ids"][0], "mf-mm-cassey");

    // Update + delete.
    let (status, upd) = send_json(
        &base,
        "PUT",
        &format!("/api/connectors/{cid}"),
        json!({"name":"Self Health v2","kind":"rest_api","base_url":base,"health_path":"/api/health","auth_env_name":"SELF_KEY","enabled":false,"minimind_ids":[]}),
    );
    assert_eq!(status, 200);
    assert_eq!(upd["name"], "Self Health v2");
    assert_eq!(upd["auth_env_name"], "SELF_KEY");
    let (status, _) = send_json(
        &base,
        "DELETE",
        &format!("/api/connectors/{cid}"),
        json!(null),
    );
    assert_eq!(status, 200);
    let (status, _) = get_json(&base, &format!("/api/connectors/{cid}"));
    assert_eq!(status, 404);
}

#[test]
fn embed_crud_and_seed() {
    let base = start();
    let (_, embeds) = get_json(&base, "/api/embeds");
    assert!(
        embeds
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["url"] == "http://127.0.0.1:8091/"),
        "seeded example embed missing"
    );

    let (status, e) = send_json(
        &base,
        "POST",
        "/api/embeds",
        json!({"name":"Docs","url":"http://127.0.0.1:9000/","kind":"docs"}),
    );
    assert_eq!(status, 201);
    let eid = e["id"].as_i64().unwrap();
    let (status, _) = send_json(&base, "DELETE", &format!("/api/embeds/{eid}"), json!(null));
    assert_eq!(status, 200);
}

#[test]
fn mcp_crud_with_assignments() {
    let base = start();
    let (status, m) = send_json(
        &base,
        "POST",
        "/api/mcp",
        json!({"name":"GitHub MCP","transport":"stdio","command_or_url":"npx -y github-mcp","enabled":true,"minimind_ids":["mf-mm-thadeus","mf-mm-ezra"]}),
    );
    assert_eq!(status, 201);
    let mid = m["id"].as_i64().unwrap();
    assert_eq!(m["minimind_ids"].as_array().unwrap().len(), 2);

    let (status, _) = send_json(&base, "DELETE", &format!("/api/mcp/{mid}"), json!(null));
    assert_eq!(status, 200);
    let (_, all) = get_json(&base, "/api/mcp");
    assert!(!all.as_array().unwrap().iter().any(|x| x["id"] == mid));
}

#[test]
fn html_pages_all_render() {
    let base = start();
    for path in [
        "/",
        "/preview",
        "/structure",
        "/structure?bot=mf-mm-ezra",
        "/miniminds",
        "/miniminds/mf-mm-cassey",
        "/spaces",
        "/reviews",
        "/connectors",
        "/embeds",
        "/mcp",
        "/deployment",
    ] {
        let (status, body) = get(&base, path);
        assert_eq!(status, 200, "GET {path} should be 200");
        assert!(
            body.contains("MF Labs"),
            "GET {path} should carry the product branding"
        );
    }
    let (_, home) = get(&base, "/");
    assert!(
        home.contains("Chat with Spark"),
        "console should have the chat panel"
    );
    assert!(
        home.contains("Spark online"),
        "header should carry the Spark status pill"
    );
    assert!(
        home.contains("Lean core"),
        "header should carry the Lean pill"
    );
    assert!(
        home.contains("Audit the SEO"),
        "console should show quick-task chips"
    );
    let (_, spaces) = get(&base, "/spaces");
    assert!(
        spaces.contains("Getting Started"),
        "seeded space should render"
    );
    let (_, dep) = get(&base, "/deployment");
    assert!(
        dep.contains("Tasks today"),
        "deployment should show the tasks-today counter"
    );
    let (_, emb) = get(&base, "/embeds");
    assert!(
        emb.contains("<iframe"),
        "embeds page should render an iframe"
    );
    assert!(
        emb.contains("Bloat meter"),
        "wrappers & embeds should carry the full bloat meter"
    );
    assert!(
        emb.contains("Connectors"),
        "connectors live in the wrappers & embeds tab"
    );
    let (_, structure) = get(&base, "/structure");
    assert!(
        structure.contains("Save harness"),
        "structure inspector should have the harness picker"
    );
    assert!(
        structure.contains("mf-mm-cassey"),
        "structure should show named Minimind cards"
    );
}

#[test]
fn deployment_stats_count_activity() {
    let base = start();
    let _ = send_json(
        &base,
        "POST",
        "/api/chat",
        json!({"content":"design a logo for a roofing company"}),
    );
    let (status, stats) = get_json(&base, "/api/deployment");
    assert_eq!(status, 200);
    assert_eq!(stats["miniminds_total"], 10);
    assert!(stats["messages_today"].as_i64().unwrap() >= 2);
    assert!(stats["tasks_today"].as_i64().unwrap() >= 2);
    assert_eq!(stats["ram_floor_gb"], 10.0);
    assert!(stats["native_estimate_gb"].as_f64().unwrap() < 10.0);
}

fn post_form(base: &str, path: &str, body: &str) -> u16 {
    match agent()
        .post(&format!("{base}{path}"))
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(body)
    {
        Ok(r) => r.status(),
        Err(ureq::Error::Status(code, _)) => code,
        Err(e) => panic!("POST form {path}: {e}"),
    }
}

#[test]
fn harness_picker_and_connector_toggle_forms_work() {
    let base = start();
    // Harness picker (Structure inspector) updates only the harness.
    let status = post_form(&base, "/form/miniminds/mf-mm-cassey/harness", "harness=n8n");
    assert_eq!(status, 200);
    let (_, bot) = get_json(&base, "/api/miniminds/mf-mm-cassey");
    assert_eq!(bot["harness"], "n8n");
    // An invalid harness is rejected (stays n8n).
    let _ = post_form(
        &base,
        "/form/miniminds/mf-mm-cassey/harness",
        "harness=bogus",
    );
    let (_, bot) = get_json(&base, "/api/miniminds/mf-mm-cassey");
    assert_eq!(bot["harness"], "n8n");

    // Connector enable toggle (Wrappers & Embeds) flips the seeded connector.
    let (_, connectors) = get_json(&base, "/api/connectors");
    let seeded = connectors
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Example FastAPI Wrapper")
        .unwrap()
        .clone();
    let cid = seeded["id"].as_i64().unwrap();
    assert_eq!(seeded["enabled"], true);
    let status = post_form(&base, &format!("/form/connectors/{cid}/toggle"), "");
    assert_eq!(status, 200);
    let (_, after) = get_json(&base, &format!("/api/connectors/{cid}"));
    assert_eq!(after["enabled"], false);
}
