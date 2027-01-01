//! The address of the page that runs in a tab. The web view's own `uri` is
//! where the tab is going: from the moment a load is asked for it names the next
//! site, while the old page still runs and can still ask for things.

use std::cell::RefCell;

use danube_shared::config;

/// What a tab committed last; `None` before its first page, and while it is
/// not certain which page that is.
#[derive(Default)]
pub(crate) struct Committed(RefCell<Option<String>>);

impl Committed {
    /// A page was committed, with `uri` as the tab's address and
    /// `resource` as its main resource's. Now and then a commit is told late,
    /// when `uri` is the next load's already: then the two differ, and the
    /// address counts as unknown until the next commit.
    pub(crate) fn note(&self, uri: &str, resource: Option<&str>) {
        let known = resource.is_some_and(|r| Self::document(r) == Self::document(uri));
        *self.0.borrow_mut() = known.then(|| uri.to_owned());
    }

    /// Whether the page that runs is of the site at `uri`.
    pub(crate) fn is_at(&self, uri: &str) -> bool {
        let origin = self.0.borrow().as_deref().and_then(config::origin);
        origin.is_some() && origin == config::origin(uri)
    }

    /// The running page's address, given the tab's `uri`: that one, when it
    /// is of the same site (a page may rewrite its own path), else the one
    /// committed.
    pub(crate) fn address(&self, uri: &str) -> Option<String> {
        if self.is_at(uri) {
            return Some(uri.to_owned());
        }
        self.0.borrow().clone()
    }

    /// `uri` without its fragment, which is not part of what was loaded.
    fn document(uri: &str) -> &str {
        uri.split('#').next().unwrap_or(uri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_being_left_is_not_the_next_site() {
        let committed = Committed::default();
        assert!(!committed.is_at("https://a.example/"));
        assert_eq!(committed.address("https://a.example/"), None);
        committed.note("https://a.example/x#top", Some("https://a.example/x"));
        assert!(committed.is_at("https://a.example/y"));
        assert_eq!(
            committed.address("https://a.example/y").as_deref(),
            Some("https://a.example/y")
        );
        // The next site's name, while a.example's page still runs.
        assert!(!committed.is_at("https://b.example/"));
        assert!(!committed.is_at("http://a.example/"));
        assert_eq!(
            committed.address("https://b.example/").as_deref(),
            Some("https://a.example/x#top")
        );
    }

    #[test]
    fn a_commit_told_late_is_not_believed() {
        let committed = Committed::default();
        committed.note("https://a.example/", Some("https://a.example/"));
        committed.note("https://b.example/", Some("https://a.example/2"));
        assert!(!committed.is_at("https://a.example/"));
        assert!(!committed.is_at("https://b.example/"));
        assert_eq!(committed.address("https://b.example/"), None);
        committed.note("https://b.example/", None);
        assert!(!committed.is_at("https://b.example/"));
        committed.note("https://b.example/", Some("https://b.example/"));
        assert!(committed.is_at("https://b.example/"));
    }

    #[test]
    fn a_page_without_a_site_is_at_none() {
        let committed = Committed::default();
        committed.note("about:blank", Some("about:blank"));
        assert!(!committed.is_at("about:blank"));
    }
}
