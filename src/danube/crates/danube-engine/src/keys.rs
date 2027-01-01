//! Sites asking for a security key (danube-webauthn): one request a tab, each
//! on a thread of its own, and the answers to the page.

use crossbeam_channel::Sender;
use tracing::{debug, warn};

use super::{emit, try_with, Engine, LINK};
use danube_shared::{config, Command, Event, Events, KeyAsk, TabId};
use danube_webauthn::{self, Refusal};
use danube_webkit::{Reply, WebView};

/// A security key request under way: the thread asking the keys has the
/// request, and the page's promise waits here, on WebKit's thread.
pub(super) struct Asking {
    tab: TabId,
    /// webauthn.js's own number for the call, which a cancel names.
    call: u64,
    pub(super) reply: Reply,
    pub(super) pins: Sender<String>,
    pub(super) cancel: Sender<()>,
}

impl Engine {
    /// Starts asking the keys for tab `tab`'s page, on a thread of its own
    /// (danube-webauthn blocks until the key answers), and puts up the bar.
    fn ask_keys(
        &mut self,
        tab: TabId,
        call: u64,
        (message, uri): (String, String),
        request: danube_webauthn::Request,
        reply: Reply,
    ) {
        // One at a time per tab, as other browsers do: the person can
        // only be touching a key for one of them.
        if self.keys.values().any(|a| a.tab == tab) {
            reply.value(&Refusal::not_allowed("A request is already pending.").to_json());
            return;
        }
        let Some(commands) = LINK.with(|l| l.borrow().as_ref().map(Events::commands)) else {
            reply.value(&Refusal::cancelled().to_json());
            return;
        };
        let id = self.next_key;
        self.next_key += 1;
        let (pins, typed) = crossbeam_channel::bounded(1);
        let (cancel, cancelled) = crossbeam_channel::bounded(1);
        emit(Event::Key(KeyAsk {
            id,
            tab,
            host: config::host(&request.origin),
            op: request.op,
            status: danube_webauthn::Status::Touch,
        }));
        self.keys.insert(
            id,
            Asking {
                tab,
                call,
                reply,
                pins,
                cancel,
            },
        );
        let spawned = std::thread::Builder::new()
            .name("security-key".into())
            .spawn(move || {
                let answer = danube_webauthn::answer(
                    &message,
                    &uri,
                    &request,
                    |status| commands.send(Command::KeyStatus(id, status)),
                    &typed,
                    &cancelled,
                );
                commands.send(Command::KeyDone(id, answer));
            });
        if let Err(error) = spawned {
            warn!(%error, "cannot start asking the security keys");
            if let Some(asking) = self.keys.remove(&id) {
                asking.reply.value(&Refusal::cancelled().to_json());
            }
            emit(Event::KeyDone(id));
        }
    }

    /// Stops tab `tab`'s request, or only the call `call` of it: the
    /// thread hears the cancel, and its answer then ends the request.
    pub(super) fn stop_keys(&self, tab: TabId, call: Option<u64>) {
        for asking in self.keys.values() {
            if asking.tab == tab && call.is_none_or(|c| c == asking.call) {
                let _ = asking.cancel.try_send(());
            }
        }
    }
}

/// A message from webauthn-bridge.js in tab `tab`: a call to start, or one
/// the page aborted. The bridge says which page it is in, and that has to
/// be the one at the address WebKit has for the tab.
pub(super) fn security_key(tab: TabId, text: &str, reply: Reply) {
    let call = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|m| Some((m.get("id")?.as_u64()?, m.get("op")?.as_str()? == "cancel")));
    let Some((call, cancel)) = call else {
        reply.value(&Refusal::cancelled().to_json());
        return;
    };
    if cancel {
        try_with(|e| e.stop_keys(tab, Some(call)));
        reply.value("{}");
        return;
    }
    let mut unanswered = Some(reply);
    try_with(|e| {
        let reply = unanswered.take().expect("taken once");
        let uri = e.page(tab).map(WebView::uri).unwrap_or_default();
        match danube_webauthn::parse(text, &uri) {
            Ok(request) => e.ask_keys(tab, call, (text.to_owned(), uri), request, reply),
            Err(refusal) => {
                debug!(tab, ?refusal, "a security key request was refused");
                reply.value(&refusal.to_json());
            }
        }
    });
    // The engine is busy only inside a call of its own that ran the loop,
    // which a page's message never comes from; the site can ask again.
    if let Some(reply) = unanswered {
        warn!(
            tab,
            "a security key request arrived while the engine was busy"
        );
        reply.value(&Refusal::not_allowed("Danube was busy. Try again.").to_json());
    }
}
