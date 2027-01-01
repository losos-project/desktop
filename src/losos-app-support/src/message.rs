//! What dockur's container says it is doing, on the page its viewer shows
//! until the guest's screen is up: `<p class="loading">Downloading Windows
//! 11 (45.5%)</p>` in `/run/shm/msg.html`.

use losos_words::t;

/// One such message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    /// The words, without the page's markup or the percentage.
    pub text: String,
    /// How far it is, from 0 to 100, where it says so.
    pub percent: Option<f64>,
}

impl Message {
    pub fn parse(html: &str) -> Self {
        let text = Self::unescape(&Self::strip(html));
        let text = text.trim().trim_end_matches('.').trim_end();
        let percent = text
            .strip_suffix("%)")
            .and_then(|rest| rest.rsplit_once('('))
            .and_then(|(words, number)| Some((words.trim_end(), number.parse().ok()?)));
        match percent {
            Some((words, percent)) => Self {
                text: words.to_owned(),
                percent: Some(percent),
            },
            None => Self {
                text: text.to_owned(),
                percent: None,
            },
        }
    }

    /// The words for the person: in their language where they are ours, and
    /// as dockur has them otherwise.
    pub fn said(&self) -> String {
        match self.text.as_str() {
            "Starting the virtual machine" => t!("Starting the virtual machine").to_owned(),
            dockurs => dockurs.to_owned(),
        }
    }

    /// Whether the guest's installer is still coming down, or being asked
    /// for or checked, rather than being unpacked and changed. One that
    /// fails the check is followed by the next download.
    pub fn downloads(&self) -> bool {
        [
            "Downloading",
            "Failed to download",
            "No working",
            "Requesting",
            "Retrying",
            "Starting",
            "Verifying",
        ]
        .iter()
        .any(|start| self.text.starts_with(start))
    }

    fn strip(html: &str) -> String {
        let mut inside = false;
        html.chars()
            .filter(|&c| {
                inside = c == '<' || (inside && c != '>');
                !inside && c != '>'
            })
            .collect()
    }

    fn unescape(text: &str) -> String {
        [
            ("&lt;", "<"),
            ("&gt;", ">"),
            ("&quot;", "\""),
            ("&#39;", "'"),
            ("&amp;", "&"),
        ]
        .iter()
        .fold(text.to_owned(), |text, (from, to)| text.replace(from, to))
    }
}

#[cfg(test)]
mod tests {
    use super::Message;

    #[test]
    fn a_retry_and_a_check_are_still_the_download() {
        assert!(Message::parse("<p>Retrying failed download in 4 seconds...</p>").downloads());
        assert!(Message::parse("<p>Verifying downloaded ISO...</p>").downloads());
        assert!(!Message::parse("<p>Adding drivers...</p>").downloads());
    }

    #[test]
    fn reads_dockurs_page() {
        let read = Message::parse("<p class=\"loading\">Downloading Windows 11 (45.5%)</p>\n");
        assert_eq!(read.text, "Downloading Windows 11");
        assert_eq!(read.percent, Some(45.5));
        assert!(read.downloads());

        let read = Message::parse("<p class=\"loading\">Adding drivers to image</p>");
        assert_eq!(
            (read.text.as_str(), read.percent),
            ("Adding drivers to image", None)
        );
        assert!(!read.downloads());
    }

    #[test]
    fn keeps_a_size_and_unescapes() {
        let read = Message::parse("<p>Building Tom&#39;s &amp; image (1.2 GB)...</p>");
        assert_eq!(read.text, "Building Tom's & image (1.2 GB)");
        assert_eq!(read.percent, None);
    }
}
