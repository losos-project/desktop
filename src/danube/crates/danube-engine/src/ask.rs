//! A page asking for a camera, a location and the like.

use super::{emit, try_with, Committed, Engine};
use danube_shared::{config, permissions::Kind, Event, PermissionAsk, TabId};
use danube_webkit::{PermissionRequest, WebView};

impl Engine {
    /// Answers a permission request from what the person said before, or
    /// asks them; always `true`, the request is this engine's to answer.
    pub(super) fn ask(
        page: &WebView,
        committed: &Committed,
        request: &PermissionRequest,
        tab: TabId,
    ) -> bool {
        let kind = match Kind::from_type_name(&request.type_name()) {
            Some(Kind::CameraAndMicrophone) => {
                let (audio, video, display) = request.user_media();
                Some(if display {
                    Kind::Screen
                } else if audio && video {
                    Kind::CameraAndMicrophone
                } else if video {
                    Kind::Camera
                } else {
                    Kind::Microphone
                })
            }
            other => other,
        };
        let Some(kind) = kind else {
            request.deny();
            return true;
        };
        // What is remembered is the origin (scheme, host and port), not the
        // host: another service on the same host is another site. A page with
        // no origin cannot be told apart from any other, so it is refused.
        // One that is being left has no say either: WebKit already gives the
        // next site's address for it.
        let uri = page.uri();
        let Some(origin) = config::origin(&uri).filter(|_| committed.is_at(&uri)) else {
            request.deny();
            return true;
        };
        let host = config::host(&uri);
        let asked = try_with(|e| match e.permissions.get(&origin, kind) {
            Some(true) => request.allow(),
            Some(false) => request.deny(),
            None => {
                let id = e.next_permission;
                e.next_permission += 1;
                e.pending
                    .insert(id, (request.clone(), origin.clone(), kind));
                emit(Event::Permission(PermissionAsk {
                    id,
                    tab,
                    host: host.clone(),
                    kind,
                }));
            }
        });
        if asked.is_none() {
            request.deny();
        }
        true
    }
}
