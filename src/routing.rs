//! Spark routing (Laya-style reflex stub) and the chat responder.
//!
//! Routing is deliberately simple and transparent: keyword scoring per
//! Minimind family, normalised into probabilities, stored as a Decision so
//! the UI can show *why* a Minimind was picked. The responder calls an
//! OpenAI-compatible endpoint when MODEL_API_URL is configured, and
//! otherwise returns a clearly-labelled offline stub reply. It never
//! pretends a stub reply came from a live model.

use crate::db::Minimind;
use serde_json::{json, Map, Value};

pub struct RouteOutcome {
    pub chosen: Minimind,
    pub scores: Value,
    pub reason: String,
}

fn family_keywords(family: &str) -> &'static [&'static str] {
    match family {
        "seo" => &[
            "seo",
            "keyword",
            "keywords",
            "google",
            "ranking",
            "rank",
            "search engine",
            "on-page",
            "on page",
            "meta title",
            "title tag",
            "e-e-a-t",
            "eeat",
            "backlink",
            "organic traffic",
            "serp",
            "audit my site",
            "local seo",
        ],
        "software_engineer" => &[
            "code",
            "coding",
            "bug in my code",
            "compile",
            "rust",
            "python code",
            "javascript",
            "function",
            "refactor",
            "build error",
            "write a program",
            "implement",
            "api endpoint",
            "crash",
            "stack trace",
        ],
        "designer" => &[
            "design",
            "logo",
            "layout",
            "colour",
            "color",
            "brand",
            "ui",
            "ux",
            "mockup",
            "wireframe",
            "look and feel",
            "poster",
            "banner",
            "style",
        ],
        "bug_hunter" => &[
            "bug bounty",
            "bounty",
            "vulnerability",
            "xss",
            "sql injection",
            "idor",
            "ssrf",
            "hackerone",
            "bugcrowd",
            "find a bug in",
            "security flaw",
        ],
        "penetration_tester" => &[
            "pentest",
            "pen test",
            "penetration",
            "red team",
            "exploit",
            "nmap",
            "privilege escalation",
            "lateral movement",
            "active directory",
        ],
        "digital_marketing" => &[
            "marketing",
            "ads",
            "campaign",
            "facebook ads",
            "lead generation",
            "funnel",
            "conversion",
            "email campaign",
            "social media",
        ],
        "deep_research" => &[
            "research",
            "investigate",
            "deep dive",
            "report on",
            "analyse the",
            "analyze the",
            "study",
            "evidence",
            "sources on",
        ],
        "competitor_research" => &[
            "competitor",
            "rival",
            "competition",
            "their pricing",
            "market share",
            "competitive",
        ],
        "scraping" => &[
            "scrape",
            "scraping",
            "crawl",
            "extract data",
            "harvest",
            "collect listings",
        ],
        "seo_advanced_strategy" => &[
            "seo strategy",
            "topical authority",
            "content cluster",
            "search strategy",
            "advanced seo",
            "programmatic seo",
        ],
        _ => &[],
    }
}

fn family_first_step(family: &str) -> &'static str {
    match family {
        "seo" => "audit the target page/site first (title, headings, internal links, E-E-A-T signals), then map the priority keywords to intent before changing anything.",
        "software_engineer" => "reproduce the problem and read the relevant code before writing anything, then make the smallest change that fixes it and run the tests.",
        "designer" => "sketch the layout as a wireframe first, lock the structure, then apply the Made Forward palette and polish.",
        "bug_hunter" => "confirm the target is in authorised scope, then recon the surface and validate one finding end-to-end before reporting.",
        "penetration_tester" => "confirm authorisation and scope in writing, then enumerate the surface methodically before any exploitation.",
        "digital_marketing" => "pin down the offer, the audience and the one conversion that matters, then pick the smallest campaign that tests it.",
        "deep_research" => "frame the exact questions, gather primary sources first, and keep a source list alongside every claim.",
        "competitor_research" => "list the rivals that matter, then compare offer, pricing and positioning from their public pages.",
        "scraping" => "identify the source, check what is public and allowed, then extract a small sample before scaling up.",
        "seo_advanced_strategy" => "map the topic cluster and search intent at the hub level before planning individual pages.",
        _ => "break the task into steps, confirm the goal, and start with the smallest verifiable piece.",
    }
}

pub fn route_message(miniminds: &[Minimind], message: &str) -> Option<RouteOutcome> {
    let enabled: Vec<&Minimind> = miniminds.iter().filter(|m| m.enabled).collect();
    if enabled.is_empty() {
        return None;
    }
    let text = format!(" {} ", message.to_lowercase());
    let mut raw: Vec<(&Minimind, f64, Vec<String>)> = Vec::new();
    for m in &enabled {
        let mut score = 0.08_f64;
        let mut hits: Vec<String> = Vec::new();
        for kw in family_keywords(&m.family) {
            if text.contains(kw) {
                score += 1.0;
                hits.push(kw.to_string());
            }
        }
        // A direct name/family mention is a strong signal.
        if text.contains(&m.name.to_lowercase()) || text.contains(&m.family.replace('_', " ")) {
            score += 1.5;
            hits.push("direct mention".to_string());
        }
        raw.push((m, score, hits));
    }
    let total: f64 = raw.iter().map(|(_, s, _)| s).sum();
    let mut pairs: Vec<(String, f64)> = raw
        .iter()
        .map(|(m, s, _)| (m.id.clone(), s / total))
        .collect();
    pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut map = Map::new();
    for (k, v) in &pairs {
        map.insert(k.clone(), json!((v * 10000.0).round() / 10000.0));
    }
    let (chosen_ref, _, chosen_hits) = raw
        .iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .expect("non-empty");
    let reason = if chosen_hits.is_empty() {
        "No strong keyword signal — routed to the highest-base-score enabled Minimind; Spark keeps the full context and can re-route.".to_string()
    } else {
        format!(
            "Matched signals for {}: {}.",
            chosen_ref.family,
            chosen_hits.join(", ")
        )
    };
    Some(RouteOutcome {
        chosen: (*chosen_ref).clone(),
        scores: Value::Object(map),
        reason,
    })
}

/// Call the configured OpenAI-compatible model endpoint. Returns the reply
/// text on success, or an Err describing the failure.
fn call_model(
    api_url: &str,
    model: &str,
    bot: &Minimind,
    user_msg: &str,
) -> Result<String, String> {
    let url = format!("{}/chat/completions", api_url.trim_end_matches('/'));
    let body = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": format!("You are {}, a Minimind in MF Labs. Role: {}. Instructions: {}", bot.name, bot.role, bot.instructions)},
            {"role": "user", "content": user_msg}
        ]
    });
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(25))
        .build();
    let resp = agent
        .post(&url)
        .set("Content-Type", "application/json")
        .send_json(body)
        .map_err(|e| format!("model endpoint request failed: {e}"))?;
    let v: Value = resp
        .into_json()
        .map_err(|e| format!("model endpoint returned non-JSON: {e}"))?;
    v.pointer("/choices/0/message/content")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "model endpoint response had no choices[0].message.content".to_string())
}

/// Produce the assistant reply for a routed message. `model_api_url` is
/// None when no model endpoint is configured.
pub fn respond(
    model_api_url: Option<&str>,
    model_name: &str,
    bot: &Minimind,
    user_msg: &str,
) -> String {
    match model_api_url {
        Some(url) if !url.trim().is_empty() => match call_model(url, model_name, bot, user_msg) {
            Ok(text) => text,
            Err(e) => format!(
                "[Model endpoint configured but unreachable — {e}]\n\nFalling back to the offline stub. {} here: my first step would be to {}",
                bot.name,
                family_first_step(&bot.family)
            ),
        },
        _ => {
            let excerpt: String = user_msg.chars().take(140).collect();
            format!(
                "[Offline stub — no model endpoint configured. Set MODEL_API_URL (and MODEL_NAME) to connect a live model.]\n\n{} ({}) received: \"{}\"\n\nMy first step would be to {}",
                bot.name,
                bot.role,
                excerpt,
                family_first_step(&bot.family)
            )
        }
    }
}

/// Ping a connector's health endpoint. Returns (up, error_message).
pub fn check_health(base_url: &str, health_path: &str) -> (bool, String) {
    let path = if health_path.starts_with('/') {
        health_path.to_string()
    } else {
        format!("/{}", health_path)
    };
    let url = format!("{}{}", base_url.trim_end_matches('/'), path);
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(4))
        .build();
    match agent.get(&url).call() {
        Ok(resp) => {
            let status = resp.status();
            if (200..300).contains(&status) {
                (true, String::new())
            } else {
                (false, format!("HTTP {status} from {url}"))
            }
        }
        Err(ureq::Error::Status(code, _)) => {
            if (200..300).contains(&code) {
                (true, String::new())
            } else {
                (false, format!("HTTP {code} from {url}"))
            }
        }
        Err(e) => (false, format!("{e} ({url})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Minimind;

    fn bot(id: &str, family: &str) -> Minimind {
        Minimind {
            id: id.to_string(),
            name: id.to_string(),
            family: family.to_string(),
            role: "r".to_string(),
            instructions: String::new(),
            harness: "LangGraph".to_string(),
            enabled: true,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn routes_seo_to_cassey() {
        let bots = vec![
            bot("mf-mm-cassey", "seo"),
            bot("mf-mm-thadeus", "software_engineer"),
            bot("mf-mm-johnella", "designer"),
        ];
        let out = route_message(
            &bots,
            "Please audit my site for SEO and check my meta title",
        )
        .unwrap();
        assert_eq!(out.chosen.id, "mf-mm-cassey");
        let p = out.scores["mf-mm-cassey"].as_f64().unwrap();
        assert!(p > 0.5, "seo probability should dominate, got {p}");
        let sum: f64 = out
            .scores
            .as_object()
            .unwrap()
            .values()
            .map(|v| v.as_f64().unwrap())
            .sum();
        assert!(
            (sum - 1.0).abs() < 0.01,
            "probabilities should sum to ~1, got {sum}"
        );
    }

    #[test]
    fn routes_pentest_to_nazh() {
        let bots = vec![
            bot("mf-mm-cassey", "seo"),
            bot("mf-mm-nazh", "penetration_tester"),
        ];
        let out = route_message(&bots, "Run a penetration test, start with nmap").unwrap();
        assert_eq!(out.chosen.id, "mf-mm-nazh");
    }

    #[test]
    fn disabled_bots_are_not_routed() {
        let mut b = bot("mf-mm-cassey", "seo");
        b.enabled = false;
        let bots = vec![b, bot("mf-mm-thadeus", "software_engineer")];
        let out = route_message(&bots, "SEO help please").unwrap();
        assert_eq!(out.chosen.id, "mf-mm-thadeus");
    }

    #[test]
    fn stub_reply_is_labelled_offline() {
        let b = bot("mf-mm-cassey", "seo");
        let r = respond(None, "spark", &b, "hello");
        assert!(r.contains("Offline stub"), "stub must be labelled: {r}");
    }

    #[test]
    fn health_check_down_for_closed_port() {
        let (up, err) = check_health("http://127.0.0.1:9", "/health");
        assert!(!up);
        assert!(!err.is_empty());
    }
}
