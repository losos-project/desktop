//! Searching inside a box's files: what the box is asked, and its answers as
//! rows for the palette.

use serde_json::{json, Value};

/// What a box is asked for at most per search and app: the palette shows
/// nine rows, and the desktop's own files share them.
pub const SEARCH_LIMIT: usize = 5;

/// The two searches inside a box's files that `losos-boxes search` makes:
/// LosOS Cloud's files and LosOS Repos' repositories, the paths
/// `losos call GET` takes.
#[must_use]
pub fn text_paths(text: &str) -> [(&'static str, String); 2] {
    let q = encode(text);
    [("cloud", "cloud"), ("git", "repos")]
        .map(|(app, route)| (app, format!("/api/{route}/text?q={q}&limit={SEARCH_LIMIT}")))
}

/// `text` as one URL component: everything but RFC 3986's unreserved
/// characters is percent-encoded, a byte at a time.
#[must_use]
pub fn encode(text: &str) -> String {
    let encoded: Vec<String> = text
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect();
    encoded.concat()
}

/// Each segment of a `/`-separated path encoded on its own, empty ones
/// dropped, as the box's own palette builds its links.
fn segments(path: &str) -> String {
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(encode)
        .collect::<Vec<_>>()
        .join("/")
}

/// The box's name in a URL `losos hosts` lists: its host without `.local`,
/// as the desktop names the box's app.
#[must_use]
pub fn box_name(url: &str) -> &str {
    let host = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = host.split(['/', ':']).next().unwrap_or(host);
    host.strip_suffix(".local").unwrap_or(host)
}

/// A box's answer to one search as rows for the palette, each with the
/// address that shows it in the box's own pages. An answer the box could
/// not give (`available: false`, an app it does not run, a search that is
/// off) has none, and so has one that is not JSON.
///
/// Each row is `{box, app, title, place, snippet, url}`: the file's name,
/// the folder or repository it is in, the text that matched as one line,
/// and where to open it. A cloud file opens its folder in LosOS Cloud,
/// which knows paths and not the ids its own links use; a line in Git
/// opens the file at that line.
#[must_use]
pub fn text_hits(base: &str, app: &str, answer: &Value) -> Vec<Value> {
    let base = base.trim_end_matches('/');
    let name = box_name(base);
    let none = Vec::new();
    let hits = match answer.get("available") {
        Some(Value::Bool(false)) => &none,
        _ => answer["hits"].as_array().unwrap_or(&none),
    };
    hits.iter()
        .filter_map(|hit| {
            let text = |key: &str| hit[key].as_str().filter(|s| !s.is_empty());
            let path = text("path")?.trim_matches('/');
            let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
            let snippet = one_line(&hit["snippet"]);
            let (place, url) = match app {
                "cloud" => (
                    if folder.is_empty() {
                        "LosOS Cloud".to_owned()
                    } else {
                        format!("LosOS Cloud › {folder}")
                    },
                    format!("{base}/cloud/files/{}", segments(folder))
                        .trim_end_matches('/')
                        .to_owned(),
                ),
                "git" => {
                    let owner = text("owner").filter(|o| is_git_name(o))?;
                    let repo = text("repo").filter(|r| is_git_name(r))?;
                    let branch = text("branch")?;
                    let line = hit["line"].as_u64().filter(|l| *l >= 1)?;
                    (
                        format!("{owner}/{repo}"),
                        format!(
                            "{base}/repos/{owner}/{repo}/src/branch/{}/{}#L{line}",
                            segments(branch),
                            segments(path)
                        ),
                    )
                }
                _ => return None,
            };
            Some(json!({
                "box": name,
                "app": app,
                "title": file,
                "place": place,
                "snippet": snippet,
                "url": url,
            }))
        })
        .collect()
}

/// An owner's or a repository's name as LosOS Repos allows it, which is what
/// goes into a link unescaped.
fn is_git_name(name: &str) -> bool {
    name.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

/// A box's snippet, alternating runs of plain and matched text, as one
/// line: the runs joined, every run of whitespace one space.
fn one_line(snippet: &Value) -> String {
    let joined: String = snippet
        .as_array()
        .map(|runs| runs.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}
