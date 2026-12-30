//! What a catalogue calls a thing that has no window of its own: a
//! runtime, a driver, a plug-in, a tool for a terminal. Read from a name or
//! a one-line summary, for the catalogues that have no field for it.

/// A name or a summary, in lower-case words.
pub struct Part {
    clauses: Vec<Vec<String>>,
}

/// What something is.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Thing {
    /// Of use only inside another app, or to the system.
    Addition,
    /// For running or building programs.
    Tool,
}

impl Part {
    pub fn of(text: &str) -> Self {
        let text = text.to_lowercase();
        let clauses = [" - ", ": ", ". "]
            .iter()
            .fold(text, |text, mark| text.replace(mark, "|"))
            .split(['|', '(', ')', ';', '[', ']'])
            // What follows a comma is a list of what the app does.
            .filter_map(|clause| clause.split(',').next())
            .map(Self::words)
            .filter(|words| !words.is_empty())
            .collect();
        Self { clauses }
    }

    /// Whether the text is about a part of something else: its main noun
    /// says so. A driver updater is an app and a printer driver is not.
    pub fn is_part(&self) -> bool {
        let is_java = |word: &String| matches!(word.as_str(), "jdk" | "jre" | "openjdk");
        self.clauses.iter().flatten().any(is_java) || self.things().next().is_some()
    }

    /// Whether it only adds to another app. On Android everything else is
    /// an app: an interpreter there has a window.
    pub fn is_addition(&self) -> bool {
        self.things().any(|thing| thing == Thing::Addition)
    }

    /// What its clauses are about.
    fn things(&self) -> impl Iterator<Item = Thing> {
        let alone = self
            .clauses
            .iter()
            .flatten()
            .any(|word| word == "standalone");
        self.clauses
            .iter()
            .filter(move |_| !alone)
            .filter_map(|words| Self::main_noun(words))
            .filter_map(Thing::named)
    }

    /// Whether it says anywhere that it is for a terminal.
    pub fn is_for_terminals(&self) -> bool {
        self.clauses
            .iter()
            .flatten()
            .any(|word| matches!(word.as_str(), "cli" | "tui" | "commandline"))
    }

    /// Words, with the ones that are often written apart joined.
    fn words(clause: &str) -> Vec<String> {
        let mut words: Vec<String> = Vec::new();
        let split = clause
            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '+' | '#' | '&')))
            .map(|word| word.trim_matches('.'))
            .filter(|word| !word.is_empty());
        for word in split {
            let joined = words.last().and_then(|last| Self::joined(last, word));
            if let Some(joined) = joined {
                words.pop();
                words.push(joined.to_owned());
            } else if word.len() > 4 && word.ends_with("cli") {
                words.push("cli".to_owned());
            } else {
                words.push(word.to_owned());
            }
        }
        words
    }

    fn joined(first: &str, second: &str) -> Option<&'static str> {
        Some(match (first, second) {
            ("plug" | "add", "in" | "ins" | "on" | "ons")
            | ("language" | "icon", "pack" | "packs") => "plugin",
            ("command", "line" | "tool" | "tools") => "commandline",
            ("development", "kit") | ("developer", "pack") | ("build", "tools") => "sdk",
            ("hosting", "bundle") | ("runtime", "installer" | "environment") => "runtime",
            ("programming" | "scripting", "language") => "compiler",
            _ => return None,
        })
    }

    /// The last word before the first one that starts to say what for, with
    /// versions and editions left out: the driver of "Printer driver 5.1
    /// for Windows".
    fn main_noun(words: &[String]) -> Option<&str> {
        let end = words.iter().position(|word| Self::goes_on(word));
        let phrase = &words[..end.unwrap_or(words.len())];
        // Alone, it is as likely an app that is called so, unless it says
        // what it is for.
        let next = end.map(|end| words[end].as_str());
        if phrase.len() < 2 && !matches!(next, Some("for" | "to" | "that" | "which" | "with")) {
            return None;
        }
        phrase
            .iter()
            .map(String::as_str)
            .rfind(|word| !Self::is_edition(word))
    }

    fn goes_on(word: &str) -> bool {
        matches!(
            word,
            "for"
                | "with"
                | "of"
                | "to"
                | "that"
                | "which"
                | "using"
                | "from"
                | "in"
                | "on"
                | "by"
                | "and"
                | "&"
                | "your"
                | "is"
                | "at"
                | "as"
                | "via"
        )
    }

    fn is_edition(word: &str) -> bool {
        let version = word.strip_prefix(['v', 'r']).unwrap_or(word);
        version.starts_with(|c: char| c.is_ascii_digit())
            || matches!(
                word,
                "x64"
                    | "x86"
                    | "arm64"
                    | "bit"
                    | "bits"
                    | "windows"
                    | "win32"
                    | "win64"
                    | "edition"
                    | "full"
                    | "core"
                    | "lts"
                    | "preview"
                    | "beta"
                    | "alpha"
                    | "stable"
                    | "nightly"
                    | "suite"
                    | "package"
                    | "pack"
                    | "latest"
                    | "msi"
                    | "exe"
                    | "light"
                    | "lite"
                    | "open"
                    | "community"
                    | "free"
                    | "refresh"
            )
    }
}

impl Thing {
    fn named(word: &str) -> Option<Self> {
        let one = word.strip_suffix('s').unwrap_or(word);
        match one {
            "driver" | "plugin" | "addin" | "extension" | "codec" | "font" | "module" => {
                Some(Self::Addition)
            }
            "buildtool" | "runtime" | "redistributable" | "sdk" | "librarie" | "framework"
            | "compiler" | "toolchain" | "interpreter" | "cli" | "commandline" | "daemon" => {
                Some(Self::Tool)
            }
            _ => ["plugin", "addin", "addon", "odbc"]
                .iter()
                .any(|end| one.ends_with(end))
                .then_some(Self::Addition),
        }
    }
}
