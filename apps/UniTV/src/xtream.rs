//! Minimal Xtream Codes API client (player_api.php).

use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct LiveStream {
    pub id: String,
    pub name: String,
    pub name_lc: String,
    pub category_id: String,
}

#[derive(Clone, Debug)]
pub struct Category {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub categories: Vec<Category>,
    pub streams: Vec<LiveStream>,
    pub summary: String,
}

/// Turns user input like `example.com:8080/`, or a pasted
/// `http://host/get.php?...` link, into `http://host:port`.
pub fn normalize_server(input: &str) -> String {
    let mut s = input.trim().to_string();
    for marker in ["/player_api.php", "/get.php", "/live/"] {
        if let Some(pos) = s.find(marker) {
            s.truncate(pos);
        }
    }
    let s = s.trim_end_matches('/');
    if s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else {
        format!("http://{s}")
    }
}

fn val_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn api(
    agent: &ureq::Agent,
    base: &str,
    user: &str,
    pass: &str,
    action: Option<&str>,
) -> Result<Value, String> {
    let mut req = agent
        .get(&format!("{base}/player_api.php"))
        .query("username", user)
        .query("password", pass);
    if let Some(action) = action {
        req = req.query("action", action);
    }
    let resp = req.call().map_err(|e| format!("Request failed: {e}"))?;
    resp.into_json::<Value>()
        .map_err(|e| format!("Invalid response from server: {e}"))
}

pub fn fetch_catalog(server: &str, user: &str, pass: &str) -> Result<Catalog, String> {
    let base = normalize_server(server);
    let (user, pass) = (user.trim(), pass.trim());
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(60))
        .user_agent("UNITV/0.1")
        .build();

    let info = api(&agent, &base, user, pass, None)?;
    let user_info = info
        .get("user_info")
        .ok_or("Server did not return account info. Is this an Xtream Codes server?")?;
    let auth = val_str(user_info.get("auth"));
    if auth != "1" {
        return Err("Login failed: check your username and password.".into());
    }
    let status = val_str(user_info.get("status"));
    let max_conn = val_str(user_info.get("max_connections"));

    let categories = api(&agent, &base, user, pass, Some("get_live_categories"))?
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|c| Category {
                    id: val_str(c.get("category_id")),
                    name: val_str(c.get("category_name")),
                })
                .filter(|c| !c.id.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let streams: Vec<LiveStream> = api(&agent, &base, user, pass, Some("get_live_streams"))?
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|s| {
                    let id = val_str(s.get("stream_id"));
                    if id.is_empty() {
                        return None;
                    }
                    let name = val_str(s.get("name"));
                    Some(LiveStream {
                        name_lc: name.to_lowercase(),
                        name,
                        id,
                        category_id: val_str(s.get("category_id")),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mut summary = format!("Connected · {} live channels", streams.len());
    if !status.is_empty() {
        summary.push_str(&format!(" · account {status}"));
    }
    if !max_conn.is_empty() {
        summary.push_str(&format!(" · max connections {max_conn}"));
    }

    Ok(Catalog {
        categories,
        streams,
        summary,
    })
}
