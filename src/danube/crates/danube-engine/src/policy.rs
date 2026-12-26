//! What WebKit asks before it follows a link or shows an answer.

use super::later;
use danube_shared::Command;
use danube_webkit::{
    ffi::{WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION, WEBKIT_POLICY_DECISION_TYPE_RESPONSE},
    PolicyDecision,
};

/// `true` once the decision is made here rather than left to WebKit.
pub(super) fn decide(decision: &PolicyDecision, kind: u32) -> bool {
    match kind {
        // What the engine cannot show is saved instead.
        WEBKIT_POLICY_DECISION_TYPE_RESPONSE => {
            if decision.is_mime_type_supported() {
                return false;
            }
            decision.download();
            true
        }
        // A middle click on a link opens it in a new tab behind this one.
        WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION => {
            if decision.mouse_button() != 2 {
                return false;
            }
            let Some(uri) = decision.uri() else {
                return false;
            };
            decision.ignore();
            later(Command::NewTab {
                uri: Some(uri),
                activate: false,
            });
            true
        }
        _ => false,
    }
}
