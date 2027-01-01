//! Web Authentication: a site asks for a security key, to register one or
//! to sign in with it. WebKit's own WebAuthn is built only for Apple's
//! ports, so on Linux `navigator.credentials` does not exist and a site
//! that needs a key (Proton, GitHub, a bank) has no way to ask for one.
//! Danube answers instead (docs/danube.md, "Security keys"):
//!
//! - webauthn.js, in the page's own world of the top frame, defines
//!   `navigator.credentials.create`/`get` and `PublicKeyCredential` as the
//!   specification has them, and turns each call into a request.
//! - webauthn-bridge.js, in a world of Danube's own in that same frame,
//!   passes the request to the engine (danube-engine) and the answer back. A frame
//!   inside the page never has the bridge, so an embedded site cannot ask
//!   in the top site's name.
//! - This module checks the request against the address WebKit has for the
//!   tab, never against anything the page says, builds the client data the
//!   key signs, and talks CTAP2 (or CTAP1, for an old U2F key) to every
//!   key on USB through Mozilla's authenticator crate, Firefox's own. In a
//!   machine those keys are the host's, which losos-tokens lends it
//!   (docs/tokens.md).
//!
//! The person sees a bar over the page naming the site, touches the key,
//! and types its PIN in the bar when the key asks for one.
//!
//! The browser's sandbox has no /dev of the host's, where a key's device
//! node appears when it is plugged in. The launcher, which runs outside it,
//! asks the keys instead ([`serve`]): the browser hands it each request
//! over a socket bound into the sandbox, with the PIN and Cancel the person
//! gives, and the launcher checks the request again before a key hears
//! of it.

#![forbid(unsafe_code)]

mod credential;
mod keys;
mod launcher;
mod origin;
mod request;
mod status;

use losos_words::t;
use serde_json::json;

pub use launcher::{answer, serve};
pub use request::{parse, Request};
pub use status::Status;

/// The page's half, in its own world of the top frame: one script in
/// three files, since all of it is inside one function. webauthn.js opens
/// it and has the encodings, credential.js the objects a page is handed,
/// and container.js `navigator.credentials` and the calls to the bridge.
pub const PAGE_SCRIPT: &str = concat!(
    include_str!("webauthn.js"),
    "\n",
    include_str!("page/credential.js"),
    "\n",
    include_str!("page/container.js"),
);
/// The bridge, in [`WORLD`].
pub const BRIDGE_SCRIPT: &str = include_str!("webauthn-bridge.js");
/// Danube's world for the bridge, which the page cannot reach.
pub const WORLD: &str = "danube-webauthn";
/// The script message handler the bridge posts to.
pub const HANDLER: &str = "danubeWebAuthn";
/// Names the launcher's socket inside the sandbox (danube-sandbox's
/// browser plan sets it).
pub const KEYS_ENV: &str = "DANUBE_KEYS";

/// Registering a new key, or signing in with one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Create,
    Get,
}

impl Op {
    /// The client data's `type`.
    fn client_data_type(self) -> &'static str {
        match self {
            Op::Create => "webauthn.create",
            Op::Get => "webauthn.get",
        }
    }

    /// What the bar says that `host` wants.
    #[must_use]
    pub fn asked_by(self, host: &str) -> String {
        match self {
            Op::Create => t!("%{host} wants you to register your security key", host),
            Op::Get => t!("%{host} wants you to sign in with your security key", host),
        }
    }
}

/// Why a request ends without a credential, as the `DOMException` name the
/// page's promise is rejected with and a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub name: &'static str,
    pub message: String,
}

impl Refusal {
    fn new(name: &'static str, message: impl Into<String>) -> Self {
        Self {
            name,
            message: message.into(),
        }
    }

    /// The bridge's form of it: name and message, which the page turns
    /// into a `DOMException`.
    #[must_use]
    pub fn to_json(&self) -> String {
        json!({ "error": { "name": self.name, "message": self.message } }).to_string()
    }

    pub fn not_allowed(message: impl Into<String>) -> Self {
        Self::new("NotAllowedError", message)
    }

    fn security(message: impl Into<String>) -> Self {
        Self::new("SecurityError", message)
    }

    fn not_supported(message: impl Into<String>) -> Self {
        Self::new("NotSupportedError", message)
    }

    /// The person pressed Cancel, or the page aborted.
    #[must_use]
    pub fn cancelled() -> Self {
        Self::not_allowed("The request was cancelled.")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn refusals_are_json_the_page_can_throw() {
        let refusal: Value = serde_json::from_str(&Refusal::cancelled().to_json()).unwrap();
        assert_eq!(refusal["error"]["name"], "NotAllowedError");
    }
}
