//! Compiling the fetched lists into the domain list and the WebKit rule
//! sets.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tracing::{info, warn};

use super::{entries, slug, write_atomic, Paths};
use crate::own::Own;
use crate::rules::{self, Blocklist, Rule};
use crate::Error;

/// WebKit refuses a rule set of more than 150,000 rules
/// (ContentExtensionParser.cpp), so a big list is split.
const RULES_PER_SET: usize = 100_000;

/// The text of a source as last fetched, or of a local file.
pub fn read_source(paths: &Paths, source: &str) -> Option<String> {
    let path = if source.starts_with('/') {
        PathBuf::from(source)
    } else {
        paths.downloads().join(slug(source)).with_extension("txt")
    };
    fs::read_to_string(path).ok()
}

/// Builds the domain list and the WebKit rule sets from the lists on disk.
pub fn compile(paths: &Paths) -> Result<(), Error> {
    let mut dns = Blocklist::default();
    let mut webkit: BTreeMap<String, String> = BTreeMap::new();

    let allow: Vec<String> = entries(paths, "allow", Own::Allow)
        .iter()
        .filter_map(|d| rules::domain(d))
        .collect();
    for name in &allow {
        dns.add(Rule::Allow {
            name: name.clone(),
            subdomains: true,
        });
    }
    // Exempt in the browser too. WebKit applies `ignore-previous-rules` only
    // within the rule set that carries it, so every set ends with it.
    let mut allow_rules = Vec::new();
    if !allow.is_empty() {
        let domains: Vec<String> = allow.iter().map(|d| format!("*{d}")).collect();
        allow_rules.push(serde_json::json!({
            "trigger": {"url-filter": ".*", "if-domain": domains},
            "action": {"type": "ignore-previous-rules"}
        }));
    }

    for source in entries(paths, "lists", Own::List) {
        let Some(text) = read_source(paths, &source) else {
            warn!(%source, "not fetched yet; skipped");
            continue;
        };
        dns.add_list(&text);
        // The browser resolves through the forwarder too, so a rule the DNS
        // half already applies would only make WebKit compile it again; what
        // is left for WebKit is what needs a URL or a page.
        let for_webkit: String = text
            .lines()
            .filter(|line| !matches!(rules::parse_line(line), Some(Rule::Block { .. })))
            .flat_map(|line| [line, "\n"])
            .collect();
        for (n, set) in content_blockers(&for_webkit, &allow_rules)
            .into_iter()
            .enumerate()
        {
            webkit.insert(format!("{}-{n}", slug(&source)), set);
        }
    }

    let dns_path = paths.dns();
    write_atomic(&dns_path, dns.write().as_bytes()).map_err(|e| Error::Write(dns_path, e))?;
    info!(domains = dns.len(), "compiled the DNS blocklist");

    // Rule sets are written first and the index last, so a browser reading
    // the index finds every set it names.
    let dir = paths.webkit();
    fs::create_dir_all(&dir).map_err(|e| Error::Write(dir.clone(), e))?;
    for (id, set) in &webkit {
        let path = dir.join(format!("{id}.json"));
        write_atomic(&path, set.as_bytes()).map_err(|e| Error::Write(path, e))?;
    }
    let index: Vec<String> = webkit.keys().cloned().collect();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            if !index.iter().any(|known| known == id) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let index_path = dir.join("index");
    write_atomic(&index_path, index.join("\n").as_bytes())
        .map_err(|e| Error::Write(index_path, e))?;
    info!(sets = webkit.len(), "compiled the WebKit content blockers");
    Ok(())
}

/// One list as WebKit content blocker rule sets, each a JSON array, with
/// `trailing` appended to every set.
///
/// A list too big for one set is split, and WebKit applies a set's
/// `ignore-previous-rules` only to the rules before it in that same set, so
/// the list's exceptions (`@@` rules) are repeated at the end of every set
/// rather than landing in the last one alone.
pub fn content_blockers(text: &str, trailing: &[serde_json::Value]) -> Vec<String> {
    let mut set = adblock::lists::FilterSet::new(true);
    set.add_filter_list(text.to_owned(), adblock::lists::ParseOptions::default());
    let Ok((rules, _)) = set.into_content_blocking() else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(rules)) = serde_json::to_value(&rules) else {
        return Vec::new();
    };
    let (exceptions, blocks): (Vec<_>, Vec<_>) = rules
        .into_iter()
        .partition(|rule| rule["action"]["type"] == "ignore-previous-rules");
    // Every set carries all the exceptions; a list with this many would
    // make each set mostly copies, and the whole of them too big to hold.
    // It is not compiled, and the last good one stays.
    if exceptions.len() > 10_000 {
        return Vec::new();
    }
    let mut tail = exceptions;
    tail.extend_from_slice(trailing);
    let per_set = RULES_PER_SET.saturating_sub(tail.len()).max(1);
    // A list of nothing but exceptions makes no set: there is nothing for
    // them to undo.
    blocks
        .chunks(per_set)
        .filter_map(|chunk| {
            let mut set = chunk.to_vec();
            set.extend_from_slice(&tail);
            serde_json::to_string(&set).ok()
        })
        .collect()
}
