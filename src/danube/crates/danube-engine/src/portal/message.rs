//! What the portal is asked and how it answers: the path of a request, the
//! options `OpenFile` takes, and the files its `file://` URIs name.

use super::PATH;
use danube_webkit::Var;
use losos_words::t;

/// `/org/freedesktop/portal/desktop/request/SENDER/TOKEN`, SENDER being
/// the caller's unique name without its colon and with `_` for each dot.
pub(super) fn request_path(unique_name: &str, token: &str) -> String {
    let sender = unique_name.trim_start_matches(':').replace('.', "_");
    format!("{PATH}/request/{sender}/{token}")
}

/// `OpenFile`'s options: the token, whether several files may be chosen,
/// and a filter for the types the page accepts, with every file as the
/// other choice, since a page's list is only a hint.
pub(super) fn options(token: &str, multiple: bool, mime_types: &[String]) -> Var {
    let mut options = vec![
        ("handle_token".to_owned(), Var::Str(token.to_owned())),
        ("multiple".to_owned(), Var::Bool(multiple)),
        ("modal".to_owned(), Var::Bool(true)),
    ];
    if !mime_types.is_empty() {
        // a(sa(us)): a name, and (0 for a glob, 1 for a MIME type, pattern).
        let accepted = mime_types
            .iter()
            .map(|m| Var::Tuple(vec![Var::U32(1), Var::Str(m.clone())]))
            .collect();
        let all = vec![Var::Tuple(vec![Var::U32(0), Var::Str("*".into())])];
        let filter =
            |name: &str, rules| Var::Tuple(vec![Var::Str(name.into()), Var::Array("(us)", rules)]);
        options.push((
            "filters".to_owned(),
            Var::Array(
                "(sa(us))",
                vec![
                    filter(t!("Accepted files"), accepted),
                    filter(t!("All files"), all),
                ],
            ),
        ));
    }
    Var::Dict(options)
}

/// The local path a `file://` URI names, with its %-escapes undone.
pub(super) fn file_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    // An empty host or localhost, then the absolute path.
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_paths_follow_the_portal() {
        assert_eq!(
            request_path(":1.42", "danube3"),
            "/org/freedesktop/portal/desktop/request/1_42/danube3"
        );
    }

    #[test]
    fn uris_become_paths() {
        assert_eq!(
            file_path("file:///run/user/1000/doc/ab12/My%20CV.pdf").as_deref(),
            Some("/run/user/1000/doc/ab12/My CV.pdf")
        );
        assert_eq!(
            file_path("file://localhost/tmp/a").as_deref(),
            Some("/tmp/a")
        );
        assert_eq!(file_path("https://example.org/a"), None);
        assert_eq!(file_path("file:///bad%2"), None);
    }

    #[test]
    fn filters_offer_the_page_types_then_everything() {
        let Var::Dict(set) = options("t", true, &["image/png".into()]) else {
            panic!()
        };
        assert!(set.contains(&("multiple".into(), Var::Bool(true))));
        let (_, Var::Array(kind, filters)) = set.iter().find(|(k, _)| k == "filters").unwrap()
        else {
            panic!()
        };
        assert_eq!(*kind, "(sa(us))");
        assert_eq!(filters.len(), 2);
        let Var::Dict(none) = options("t", false, &[]) else {
            panic!()
        };
        assert!(!none.iter().any(|(k, _)| k == "filters"));
    }
}
