//! The boxes `losos` knows, from what `losos hosts` prints.

/// The URLs `losos hosts` lists: each host's line starts in the first
/// column with its URL, and the lines under it are indented.
pub fn logged_in_hosts(output: &str) -> impl Iterator<Item = &str> {
    output
        .lines()
        .filter(|line| !line.starts_with(char::is_whitespace))
        .filter_map(|line| line.split_whitespace().next())
        .filter(|url| url.contains("://"))
}

/// The boxes among those, from `losos --lang en hosts`: the word after a
/// host's URL is its kind, and an edge has no files to search.
pub fn logged_in_boxes(output: &str) -> impl Iterator<Item = &str> {
    output
        .lines()
        .filter(|line| !line.starts_with(char::is_whitespace))
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, words.next()?))
        })
        .filter(|(url, kind)| url.contains("://") && *kind == "box")
        .map(|(url, _)| url)
}

/// The boxes `losos` remembers an edge address for, from
/// `losos --lang en hosts`: each box's URL with the address under it on its
/// `away from home:` line (losos.access.throughEdge on the box, remembered
/// at `losos login`).
pub fn remembered_boxes(output: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut current: Option<&str> = None;
    for line in output.lines() {
        if !line.starts_with(char::is_whitespace) {
            current = logged_in_boxes(line).next();
        } else if let (Some(url), Some(edge)) =
            (current, line.trim_start().strip_prefix("away from home:"))
        {
            // Both end up on an entry's Exec lines.
            let edge = edge.trim();
            if edge.starts_with("https://") && plain_url(edge) && plain_url(url) {
                found.push((url.to_owned(), edge.to_owned()));
            }
        }
    }
    found
}

/// Whether `url` holds only what a host name, a port and a scheme need, so
/// that it can go on an `Exec` line as it is.
fn plain_url(url: &str) -> bool {
    url.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-_:/".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_losos_hosts() {
        let output = "https://mattbox.local  box\n  host key: AAAA BBBB\n  your key: CCCC\n\
                      http://edge.example  edge\n  host key: DDDD\n";
        assert_eq!(
            logged_in_hosts(output).collect::<Vec<_>>(),
            ["https://mattbox.local", "http://edge.example"]
        );
        assert_eq!(
            logged_in_hosts("You are not logged in to any host.\n").count(),
            0
        );
    }

    #[test]
    fn searches_only_boxes() {
        let output = "https://mattbox.local  box\n  host key: AAAA BBBB\n\
                      http://edge.example  edge\n  host key: DDDD\n";
        assert_eq!(
            logged_in_boxes(output).collect::<Vec<_>>(),
            ["https://mattbox.local"]
        );
    }

    #[test]
    fn remembers_the_boxes_with_an_edge() {
        let output = "http://mattbox.local  box\n  host key: AAAA\n  your key: BBBB\n  \
                      away from home: https://mattbox.losos.cfd\n\
                      http://otherbox.local  box\n  host key: CCCC\n\
                      https://edge.example  edge\n  away from home: https://nope.example\n\
                      http://evil.local  box\n  away from home: http://plain.example\n\
                      http://worse.local  box\n  away from home: https://x.example/;rm\n";
        assert_eq!(
            remembered_boxes(output),
            [(
                "http://mattbox.local".to_owned(),
                "https://mattbox.losos.cfd".to_owned()
            )]
        );
    }
}
