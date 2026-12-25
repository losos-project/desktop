//! An extension's strings in the person's language, from `_locales`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

/// The strings of one language, from `_locales/<lang>/messages.json`,
/// with the default locale's behind them.
#[derive(Debug, Default)]
pub struct Locale {
    messages: HashMap<String, Value>,
}

impl Locale {
    pub fn load(dir: &Path, lang: &str, default_locale: Option<&str>) -> Self {
        let mut messages = HashMap::new();
        // The default locale first, then the person's language over it:
        // `sk` falls back to `en` for what it lacks, and `pt_BR` tries
        // `pt` as Chrome does.
        let short = lang.split(['_', '-']).next().unwrap_or(lang);
        let mut chain: Vec<&str> = Vec::new();
        chain.extend(default_locale);
        chain.push(short);
        chain.push(lang);
        for code in chain {
            // A locale is one plain name (`en`, `pt-BR`), not a path.
            if code.is_empty()
                || !code
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            {
                continue;
            }
            let path = dir
                .join("_locales")
                .join(code.replace('-', "_"))
                .join("messages.json");
            let Ok(text) = fs::read_to_string(path) else {
                continue;
            };
            let Ok(Value::Object(map)) =
                serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
            else {
                continue;
            };
            for (name, entry) in map {
                messages.insert(name.to_lowercase(), entry);
            }
        }
        Self { messages }
    }

    /// `__MSG_name__` in `text` replaced by the name's message.
    pub fn substitute(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(start) = rest.find("__MSG_") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 6..];
            match after.find("__") {
                Some(end) => {
                    let name = &after[..end];
                    match self.message(name) {
                        Some(message) => out.push_str(&message),
                        None => out.push_str(&rest[start..start + 6 + end + 2]),
                    }
                    rest = &after[end + 2..];
                }
                None => {
                    out.push_str(&rest[start..]);
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// The message named `name`, with its placeholders' content in it
    /// (no substitutions given, as a manifest string has none).
    pub fn message(&self, name: &str) -> Option<String> {
        let entry = self.messages.get(&name.to_lowercase())?;
        let message = entry["message"].as_str()?;
        Some(expand_placeholders(message, &entry["placeholders"], &[]))
    }

    /// The messages as JSON, for `chrome.i18n` in the extension's pages.
    pub fn json(&self) -> String {
        serde_json::to_string(&self.messages).unwrap_or_else(|_| "{}".into())
    }
}

/// `$name$` placeholders replaced by their content, with `$1`..`$9` in
/// them taken from `substitutions`, as `chrome.i18n.getMessage` does.
fn expand_placeholders(message: &str, placeholders: &Value, substitutions: &[String]) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(start) = rest.find('$') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(more) = after.strip_prefix('$') {
            out.push('$');
            rest = more;
            continue;
        }
        if let Some(digit) = after.chars().next().and_then(|c| c.to_digit(10)) {
            if digit > 0 {
                out.push_str(
                    substitutions
                        .get(digit as usize - 1)
                        .map_or("", String::as_str),
                );
            }
            rest = &after[1..];
            continue;
        }
        match after.find('$') {
            Some(end) => {
                let name = &after[..end];
                let content = placeholders
                    .as_object()
                    .and_then(|o| o.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)))
                    .and_then(|(_, p)| p["content"].as_str());
                match content {
                    Some(content) => {
                        out.push_str(&expand_placeholders(content, &Value::Null, substitutions))
                    }
                    None => out.push_str(&rest[start..start + 1 + end + 1]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push('$');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_substitute() {
        let dir = std::env::temp_dir().join(format!("danube-locale-{}", std::process::id()));
        fs::create_dir_all(dir.join("_locales/en")).unwrap();
        fs::create_dir_all(dir.join("_locales/sk")).unwrap();
        fs::write(
            dir.join("_locales/en/messages.json"),
            r#"{"extName": {"message": "Bitwarden"}, "hello": {"message": "Hi $NAME$, $1 $$", "placeholders": {"name": {"content": "$2"}}}}"#,
        )
        .unwrap();
        fs::write(
            dir.join("_locales/sk/messages.json"),
            r#"{"extName": {"message": "Bitwarden SK"}}"#,
        )
        .unwrap();
        let locale = Locale::load(&dir, "sk-SK", Some("en"));
        assert_eq!(
            locale.substitute("__MSG_extName__ x __MSG_missing__"),
            "Bitwarden SK x __MSG_missing__"
        );
        assert_eq!(
            expand_placeholders(
                "Hi $NAME$, $1 $$",
                &locale.messages["hello"]["placeholders"],
                &["a".into(), "b".into()]
            ),
            "Hi b, a $"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
