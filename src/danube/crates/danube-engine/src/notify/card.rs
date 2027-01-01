//! What a download's notification says, and the arguments that show it.

use crate::emit;
use danube_shared::Event;
use danube_webkit::Var;

/// What one notification says.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub summary: String,
    pub body: String,
    /// 0 to 100, drawn as a progress bar.
    pub progress: Option<u8>,
    /// Stays until replaced or dismissed, with a Cancel button: the
    /// download is still running. The last card of a download is neither.
    pub running: bool,
}

/// `Notify`'s arguments for `card`, replacing notification `replaces`.
pub(super) fn notify_args(replaces: u32, card: &Card) -> Var {
    let mut hints = vec![
        (
            "desktop-entry".to_owned(),
            Var::Str("org.losos.Danube".into()),
        ),
        (
            "category".to_owned(),
            Var::Str(
                if card.running {
                    "transfer"
                } else {
                    "transfer.complete"
                }
                .into(),
            ),
        ),
    ];
    if let Some(value) = card.progress {
        hints.push(("value".into(), Var::I32(value.into())));
    }
    let (actions, timeout) = if card.running {
        // Kept, not expired: the server keeps a notification with no
        // timeout until it is replaced or dismissed. `resident` keeps it
        // after Cancel is pressed, until the card saying it was cancelled
        // replaces it.
        hints.push(("resident".into(), Var::Bool(true)));
        (vec!["cancel".to_owned(), "Cancel".to_owned()], 0)
    } else {
        // The server's own timeout for the last card.
        (Vec::new(), -1)
    };
    Var::Tuple(vec![
        Var::Str("Danube".into()),
        Var::U32(replaces),
        Var::Str("org.losos.Danube".into()),
        Var::Str(card.summary.clone()),
        Var::Str(card.body.clone()),
        Var::Strings(actions),
        Var::Dict(hints),
        Var::I32(timeout),
    ])
}

/// Without a notification server, only how a download ended is said, in
/// the window's toasts, as before there were notifications.
pub(super) fn toast(card: &Card) {
    if !card.running {
        emit(Event::Notice(if card.body.is_empty() {
            card.summary.clone()
        } else {
            format!("{}: {}", card.summary, card.body)
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_cards_stay_and_offer_cancel() {
        let card = Card {
            summary: "a.iso".into(),
            body: String::new(),
            progress: Some(40),
            running: true,
        };
        let Var::Tuple(args) = notify_args(7, &card) else {
            panic!()
        };
        assert_eq!(args[1], Var::U32(7));
        assert_eq!(
            args[5],
            Var::Strings(vec!["cancel".into(), "Cancel".into()])
        );
        assert_eq!(args[7], Var::I32(0));
        let Var::Dict(hints) = &args[6] else { panic!() };
        assert!(hints.contains(&("value".into(), Var::I32(40))));
        assert!(hints.contains(&("resident".into(), Var::Bool(true))));

        let done = Card {
            running: false,
            progress: None,
            ..card
        };
        let Var::Tuple(args) = notify_args(7, &done) else {
            panic!()
        };
        assert_eq!(args[5], Var::Strings(Vec::new()));
        assert_eq!(args[7], Var::I32(-1));
    }
}
