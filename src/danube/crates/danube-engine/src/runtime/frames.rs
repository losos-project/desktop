//! Which frames of a tab an extension's script goes to.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::Context;

/// Each frame's id, with the token of the context that runs the script
/// there; without one it runs through the web view, which reaches the main
/// frame only.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Frames(pub(super) Vec<(u32, Option<String>)>);

impl Frames {
    /// The frames `target` names, or the main one and, for `allFrames`, every
    /// one with a context in `scripts`. A frame may be another site's than the
    /// tab's page: one whose address the extension does not reach is left out,
    /// or, named by its id, refuses the whole (`None`). The main frame, 0, is
    /// judged by the tab's address before.
    pub(super) fn named<'c>(
        target: &Value,
        scripts: impl Iterator<Item = &'c Context>,
        reaches: impl Fn(&str) -> bool,
    ) -> Option<Self> {
        let (open, shut): (Vec<&Context>, Vec<&Context>) = scripts.partition(|c| reaches(&c.url));
        let open: HashMap<u32, &Context> = open.into_iter().map(|c| (c.frame_id, c)).collect();
        let shut: HashSet<u32> = shut
            .into_iter()
            .map(|c| c.frame_id)
            .filter(|id| *id != 0 && !open.contains_key(id))
            .collect();
        let mut ids: Vec<u32> = match target["frameIds"].as_array() {
            Some(ids) => ids
                .iter()
                .filter_map(Value::as_u64)
                .filter_map(|id| u32::try_from(id).ok())
                .collect(),
            None if target["allFrames"].as_bool() == Some(true) => {
                open.keys().copied().chain([0]).collect()
            }
            None => vec![0],
        };
        ids.sort_unstable();
        ids.dedup();
        let refused = ids.iter().any(|id| shut.contains(id));
        (!refused).then(|| {
            Self(
                ids.into_iter()
                    .map(|id| (id, open.get(&id).map(|c| c.token.clone())))
                    .collect(),
            )
        })
    }

    /// The same frames for the extension's own world, or for the `main` one,
    /// where no context of the extension's runs scripts.
    pub(super) fn in_world(self, main: bool) -> Self {
        Self(
            self.0
                .into_iter()
                .map(|(id, token)| (id, token.filter(|_| !main)))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::runtime::context::Kind;

    /// The ids and tokens for `target` in a tab at a.example with its own
    /// subframe 2 and a subframe 3 of ads.example's, for an extension that
    /// reaches a.example alone.
    fn named(target: &Value) -> Option<Vec<(u32, Option<String>)>> {
        let context = |frame_id: u32, url: &str| Context {
            token: format!("t{frame_id}"),
            public: String::new(),
            ext: "a".into(),
            kind: Kind::Content,
            view: None,
            tab: Some(1),
            frame_id,
            url: url.into(),
        };
        let all = [
            context(0, "https://a.example/"),
            context(2, "https://a.example/f"),
            context(3, "https://ads.example/"),
        ];
        Frames::named(target, all.iter(), |url| {
            url.starts_with("https://a.example/")
        })
        .map(|frames| frames.0)
    }

    fn token(id: u32) -> (u32, Option<String>) {
        (id, Some(format!("t{id}")))
    }

    #[test]
    fn frames_of_other_sites_are_left_out_or_refused() {
        assert_eq!(named(&json!({"tabId": 1})), Some(vec![token(0)]));
        assert_eq!(
            named(&json!({"allFrames": true})),
            Some(vec![token(0), token(2)])
        );
        assert_eq!(
            named(&json!({"frameIds": [2, 0, 2]})),
            Some(vec![token(0), token(2)])
        );
        assert_eq!(named(&json!({"frameIds": [3]})), None);
        assert_eq!(named(&json!({"frameIds": [0, 3], "allFrames": true})), None);
        // A frame the extension's world never came to is reported later.
        assert_eq!(named(&json!({"frameIds": [9]})), Some(vec![(9, None)]));
    }

    #[test]
    fn the_pages_own_world_has_no_context() {
        let frames = Frames(vec![token(0), token(2)]);
        assert_eq!(frames.in_world(true), Frames(vec![(0, None), (2, None)]));
    }
}
