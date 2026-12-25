//! Starting the runtime: the scheme, the views' settings, and every enabled
//! extension.

use std::collections::{HashMap, HashSet};

use super::api::CHROME_UA;
use super::{with, Options, Runtime};
use crate::try_with;
use danube_extensions::{grants::Grants, store::Store, token::Secrets};
use danube_webkit::{self, Display, NetworkSession, WebContext};

impl Runtime {
    /// Registers the scheme and loads every enabled extension. `display`,
    /// `session` and `content` are the engine's: the extension views share
    /// the first two, and content scripts go into the third.
    pub fn new(options: Options, display: &Display, session: &NetworkSession) -> Self {
        let context = WebContext::global();
        let security = context.security_manager();
        // Secure, so extension pages are secure contexts (crypto.subtle,
        // which a password manager lives on); CORS-enabled, so pages can
        // fetch web-accessible resources with the header the scheme sets.
        security.register_uri_scheme_as_secure("chrome-extension");
        security.register_uri_scheme_as_cors_enabled("chrome-extension");
        context.register_uri_scheme("chrome-extension", |request| {
            if try_with(|e| with(e, |rt, _| rt.serve(&request)))
                .flatten()
                .is_none()
            {
                request.finish_error("the extension runtime is busy");
            }
        });

        // An extension's pages may open windows. There are no developer
        // tools, so an extension's console is only seen here: on stdout,
        // when danube::extensions traces.
        let settings = danube_webkit::Settings::new(true, tracing::enabled!(tracing::Level::TRACE));
        settings.set_user_agent(CHROME_UA);

        let mut rt = Self {
            store: Store::new(&options.home),
            lang: options.lang,
            data: options.home.join(".local/share/danube/extension-data"),
            display: display.clone(),
            session: session.clone(),
            settings,
            managers: HashMap::new(),
            pages: HashMap::new(),
            _context: context,
            secrets: Secrets::default(),
            grants: Grants::default(),
            loaded: Vec::new(),
            views: Vec::new(),
            next_view: 1,
            contexts: HashMap::new(),
            next_frame_id: 1,
            waiters: HashMap::new(),
            queues: HashMap::new(),
            acks: HashMap::new(),
            next_seq: 1,
            dropped: Vec::new(),
            stale: HashSet::new(),
            pending: HashMap::new(),
            next_request: 1,
            ports: HashMap::new(),
            next_port: 1,
            alarms: HashMap::new(),
            storage: HashMap::new(),
            flush_source: None,
            download_names: HashMap::new(),
            next_download: 1,
            next_notification: 1,
            popup: None,
            first_views_before: false,
        };
        rt.load_all();
        // A context has 10 to 20 seconds to come back for what waits for
        // it; an extension's page does at once unless it is gone.
        danube_webkit::timeout_add(10_000, || {
            try_with(|e| with(e, |rt, _| rt.sweep()));
            true
        });
        rt
    }
}
