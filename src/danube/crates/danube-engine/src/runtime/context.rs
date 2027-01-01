//! The contexts api.js runs in: what each is, where its messages come from,
//! and what lets a new one in (`hello`).

use serde_json::Value;

use danube_shared::TabId;

/// Where a context runs, which decides what it receives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A content script's isolated world in a tab's frame.
    Content,
    /// An extension page in a tab: an options page, or an iframe of the
    /// extension's in a web page.
    Tab,
    Background,
    Popup,
    Offscreen,
}

impl Kind {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "content" => Kind::Content,
            "tab" => Kind::Tab,
            "background" => Kind::Background,
            "popup" => Kind::Popup,
            "offscreen" => Kind::Offscreen,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Content => "content",
            Kind::Tab => "tab",
            Kind::Background => "background",
            Kind::Popup => "popup",
            Kind::Offscreen => "offscreen",
        }
    }

    /// chrome.runtime.getContexts's name for it.
    pub(super) fn context_type(self) -> &'static str {
        match self {
            Kind::Content | Kind::Tab => "TAB",
            Kind::Background => "BACKGROUND",
            Kind::Popup => "POPUP",
            Kind::Offscreen => "OFFSCREEN_DOCUMENT",
        }
    }
}

/// One place api.js runs: a frame of a page, in one world.
#[derive(Clone, Debug)]
pub struct Context {
    /// What it shows for every call it makes; no one else is told.
    pub(super) token: String,
    /// What others may know it by: Chrome's `documentId`.
    pub(super) public: String,
    pub(super) ext: String,
    pub(super) kind: Kind,
    /// The hidden view it is in, if not a tab.
    pub(super) view: Option<u64>,
    pub(super) tab: Option<TabId>,
    /// Chrome's frame id: 0 for the main frame, a number of its own for
    /// each other context (worlds cannot see each other to agree on one).
    pub(super) frame_id: u32,
    pub(super) url: String,
}

/// Which content manager, and which script world of it, a script message
/// came through. The web view says that, not the script.
#[derive(Clone)]
pub enum Origin {
    /// The page's own world in a tab, which any web page can reach.
    Tab(TabId),
    /// An extension's isolated world in a tab (its content scripts), by the
    /// world's name.
    Content(TabId, String),
    View(u64),
}

impl Origin {
    /// Whether `context` is the one this origin registered.
    pub fn owns(&self, context: &Context) -> bool {
        match self {
            Origin::Tab(tab) => context.tab == Some(*tab) && context.kind != Kind::Content,
            Origin::Content(tab, _) => context.tab == Some(*tab) && context.kind == Kind::Content,
            Origin::View(serial) => context.view == Some(*serial),
        }
    }
}

/// What a context says of itself in its `hello`.
pub struct Claim<'a> {
    pub(super) ext: &'a str,
    pub(super) kind: Kind,
    world: &'a str,
    secret: &'a str,
}

/// What Danube knows of the extension a claim names.
pub struct Known<'a> {
    /// The name of its isolated world.
    pub(super) world: &'a str,
    /// What api.js carries on its own pages, and nowhere else.
    pub(super) secret: &'a str,
    /// Whose hidden view the message came from, if from one.
    pub(super) view: Option<&'a str>,
}

impl<'a> Claim<'a> {
    pub fn read(info: &'a Value) -> Result<Self, &'static str> {
        let text = |key: &str| info[key].as_str().unwrap_or_default();
        let kind = Kind::from_name(text("kind")).ok_or("unknown context kind")?;
        Ok(Self {
            ext: text("ext"),
            kind,
            world: text("world"),
            secret: text("secret"),
        })
    }

    /// Whether a message from `origin` may speak for the extension it
    /// names, which `known` describes. A page runs whatever its extension
    /// likes, so nothing it says of itself counts without that extension's
    /// own secret, and a hidden view belongs to one extension only.
    pub fn check(&self, origin: &Origin, known: &Known) -> Result<(), &'static str> {
        if let Origin::Content(_, named) = origin {
            // An isolated world is reachable only by what was injected
            // into it, and WebKit says which world this message came from:
            // not the page, whatever world the message claims.
            let own =
                self.world == known.world && self.world == named && self.kind == Kind::Content;
            return if own { Ok(()) } else { Err("wrong world") };
        }
        if !self.world.is_empty() || self.kind == Kind::Content {
            return Err("wrong world");
        }
        if matches!(origin, Origin::View(_)) && known.view != Some(self.ext) {
            return Err("not this extension's view");
        }
        if known.secret.is_empty() || self.secret != known.secret {
            return Err("not an extension page");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What a page saying `ext`, `kind`, `world` and `secret` is told by a
    /// Danube with extension `b`, when it comes from `origin`.
    fn said(origin: &Origin, view: Option<&str>, claim: [&str; 4]) -> Result<(), &'static str> {
        let info =
            json!({"ext": claim[0], "kind": claim[1], "world": claim[2], "secret": claim[3]});
        Claim::read(&info)?.check(
            origin,
            &Known {
                world: "ext-b",
                secret: "b's",
                view,
            },
        )
    }

    #[test]
    fn a_page_speaks_only_for_the_extension_whose_secret_it_has() {
        let tab = Origin::Tab(1);
        assert_eq!(said(&tab, None, ["b", "tab", "", "b's"]), Ok(()));
        assert_eq!(
            said(&tab, None, ["b", "tab", "", "a's"]),
            Err("not an extension page")
        );
        assert_eq!(
            said(&tab, None, ["b", "tab", "", ""]),
            Err("not an extension page")
        );
        assert_eq!(
            said(&tab, None, ["b", "content", "ext-b", "b's"]),
            Err("wrong world")
        );
        assert_eq!(
            said(&tab, None, ["b", "worker", "", "b's"]),
            Err("unknown context kind")
        );
    }

    #[test]
    fn a_hidden_view_speaks_only_for_its_own_extension() {
        let view = Origin::View(7);
        assert_eq!(
            said(&view, Some("b"), ["b", "background", "", "b's"]),
            Ok(())
        );
        assert_eq!(
            said(&view, Some("b"), ["b", "background", "", "a's"]),
            Err("not an extension page")
        );
        assert_eq!(
            said(&view, Some("a"), ["b", "background", "", "b's"]),
            Err("not this extension's view")
        );
    }

    #[test]
    fn a_content_script_speaks_only_from_its_extensions_world() {
        let from = |world: &str| Origin::Content(1, world.to_owned());
        assert_eq!(
            said(&from("ext-b"), None, ["b", "content", "ext-b", ""]),
            Ok(())
        );
        assert_eq!(
            said(&from("ext-a"), None, ["b", "content", "ext-b", ""]),
            Err("wrong world")
        );
        assert_eq!(
            said(&from("ext-a"), None, ["b", "content", "ext-a", ""]),
            Err("wrong world")
        );
        assert_eq!(
            said(&from("ext-b"), None, ["b", "tab", "ext-b", "b's"]),
            Err("wrong world")
        );
    }
}
