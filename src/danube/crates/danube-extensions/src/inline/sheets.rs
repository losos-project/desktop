//! Style sheets as `data:` copies: the files a sheet names, and the script
//! that swaps a `<link>` added later for the copy the page carries.

use std::fs;
use std::path::Path;

use base64::Engine as _;

use super::{read, resolve};
use crate::mime::content_type;

/// A style sheet's `url()`s, which would not load in the opaque page:
/// each of the extension's own files becomes a `data:` address.
pub(super) fn urls(css: &str, dir: &Path, base: &str, sheet: &str) -> String {
    let mut budget = Budget::new();
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("url(") {
        out.push_str(&rest[..at + 4]);
        rest = &rest[at + 4..];
        let Some(end) = rest.find(')') else { break };
        let reference = rest[..end].trim().trim_matches(['"', '\'']);
        // A file used again and again would grow the sheet without end, so
        // what is inlined is capped; the rest keeps its address.
        let inlined = resolve(base, sheet, reference).and_then(|path| {
            let bytes = read(dir, &path)?;
            budget.spend(bytes.len())?;
            Some(data_url(content_type(&path), &bytes))
        });
        match inlined {
            Some(url) => out.extend(["\"", &url, "\""]),
            None => out.push_str(&rest[..end]),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// How many bytes of files one style sheet may take in.
struct Budget(usize);

impl Budget {
    fn new() -> Self {
        Self(8 << 20)
    }

    /// Takes `bytes` from what is left, or `None` when there is not that much.
    fn spend(&mut self, bytes: usize) -> Option<()> {
        self.0 = self.0.checked_sub(bytes)?;
        Some(())
    }
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

/// The script that swaps a `<link>` to one of the style sheets beside
/// `page` for its `data:` copy, or `None` when there are none.
pub(super) fn sheets_script(dir: &Path, base: &str, page: &str) -> Option<String> {
    let folder = page.rsplit_once('/').map_or("", |(f, _)| f);
    let mut sheets = serde_json::Map::new();
    for entry in fs::read_dir(dir.join(folder)).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_sheet = Path::new(&name).extension().is_some_and(|e| e == "css");
        if !is_sheet || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let path = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        let Some(css) = read(dir, &path) else {
            continue;
        };
        let css = urls(&String::from_utf8_lossy(&css), dir, base, &path);
        sheets.insert(
            format!("{base}{path}"),
            data_url("text/css", css.as_bytes()).into(),
        );
    }
    if sheets.is_empty() {
        return None;
    }
    Some(format!(
        r#"(() => {{
  const sheets = {};
  const swap = (v) => {{
    try {{
      return sheets[new URL(String(v), location.href).href] || v;
    }} catch (e) {{
      return v;
    }}
  }};
  const set = Element.prototype.setAttribute;
  Element.prototype.setAttribute = function (name, value) {{
    if (this instanceof HTMLLinkElement && String(name).toLowerCase() === "href") value = swap(value);
    return set.call(this, name, value);
  }};
  const href = Object.getOwnPropertyDescriptor(HTMLLinkElement.prototype, "href");
  Object.defineProperty(HTMLLinkElement.prototype, "href", {{
    get: href.get,
    set(v) {{
      href.set.call(this, swap(v));
    }},
    configurable: true,
  }});
}})();"#,
        serde_json::Value::Object(sheets)
    ))
}
