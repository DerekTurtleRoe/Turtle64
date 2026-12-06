//! Opt-in update check against GitHub Releases. Only ever contacts
//! `api.github.com`, only when the user has enabled it (or clicks "Check
//! now"), and never downloads or installs anything.

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

const API_URL: &str = "https://api.github.com/repos/derekturtleroe/Turtle64/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateResult {
    UpToDate,
    Available { version: String, url: String },
    Failed(String),
}

/// Parses `v1.2.3` / `1.2` style versions into numeric components, ignoring
/// any pre-release/build suffix.
fn parse_version(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next()?;
    let parts: Option<Vec<u64>> = core.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| !p.is_empty())
}

/// Compares numeric version components, ignoring pre-release and build suffixes.
/// Returns false when either version cannot be parsed.
pub fn is_newer(current: &str, latest: &str) -> bool {
    let (Some(mut c), Some(mut l)) = (parse_version(current), parse_version(latest)) else {
        return false;
    };
    let n = c.len().max(l.len());
    c.resize(n, 0);
    l.resize(n, 0);
    l > c
}

/// Interprets a GitHub latest-release JSON response without performing network I/O.
pub fn evaluate(current: &str, body: &str) -> UpdateResult {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return UpdateResult::Failed("unexpected response from GitHub".into());
    };
    let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) else {
        return UpdateResult::Failed("no release found".into());
    };
    if is_newer(current, tag) {
        let url = v.get("html_url").and_then(|u| u.as_str()).unwrap_or("https://github.com/derekturtleroe/Turtle64/releases").to_string();
        UpdateResult::Available { version: tag.trim_start_matches(['v', 'V']).to_string(), url }
    } else {
        UpdateResult::UpToDate
    }
}

/// Starts the check on a background thread.
pub fn spawn_check() -> Receiver<UpdateResult> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(fetch());
    });
    rx
}

fn fetch() -> UpdateResult {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
    let response = agent
        .get(API_URL)
        .header("User-Agent", concat!("Turtle64/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call();
    match response {
        Ok(mut r) => match r.body_mut().with_config().limit(1024 * 1024).read_to_string() {
            Ok(body) => evaluate(env!("CARGO_PKG_VERSION"), &body),
            Err(e) => UpdateResult::Failed(e.to_string()),
        },
        Err(ureq::Error::StatusCode(404)) => UpdateResult::Failed("No stable release found, or the repository is unavailable.".into()),
        Err(e) => UpdateResult::Failed(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.1.0", "v0.2.0"));
        assert!(is_newer("0.9.9", "1.0"));
        assert!(!is_newer("1.0.0", "1.0"));
        assert!(!is_newer("1.2.0", "1.1.9"));
        assert!(!is_newer("1.0.0", "garbage"));
        assert!(!is_newer("1.0.0", "1.0.0-beta.1"));
    }

    #[test]
    fn evaluates_release_json() {
        let body = r#"{"tag_name":"v9.0.0","html_url":"https://example.test/r"}"#;
        assert_eq!(evaluate("0.1.0", body), UpdateResult::Available { version: "9.0.0".into(), url: "https://example.test/r".into() });
        assert_eq!(evaluate("9.0.0", body), UpdateResult::UpToDate);
        assert!(matches!(evaluate("1.0.0", "<html>"), UpdateResult::Failed(_)));
    }
}
