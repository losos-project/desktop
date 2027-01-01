//! A page's file upload (docs/danube.md, "Uploading files"): WebKit's
//! file chooser request answered through the desktop's file chooser
//! portal, `org.freedesktop.portal.FileChooser.OpenFile`, which the
//! sandbox's bus proxy lets Danube call. The portal shows the desktop's
//! own dialog outside the sandbox, and hands back the chosen files
//! through the document portal: the sandbox sees only those, under
//! `$XDG_RUNTIME_DIR/doc` (sandbox.rs in danube, "the document portal").
//!
//! On WebKit's thread, over `GDBus`. A portal call answers with the path of
//! a request object, and the person's choice comes later as that object's
//! `Response` signal, so each WebKit request is kept by the path it will
//! be answered on until then.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::{Rc, Weak};

mod message;
use tracing::{debug, warn};

use crate::emit;
use danube_shared::Event;
use danube_webkit::{Arg, Bus, FileChooserRequest, Method, Var, WebContext};
use message::{file_path, options, request_path};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";

pub struct FileChooser {
    /// `None` until the first upload, and for good once there is no bus.
    bus: Option<Bus>,
    /// Requests waiting for the person, by the request object's path.
    waiting: HashMap<String, FileChooserRequest>,
    next: u64,
    me: Weak<RefCell<FileChooser>>,
}

impl FileChooser {
    pub fn new() -> Rc<RefCell<Self>> {
        Rc::new_cyclic(|me| {
            RefCell::new(Self {
                bus: None,
                waiting: HashMap::new(),
                next: 1,
                me: me.clone(),
            })
        })
    }

    /// Shows the web processes the files a page is given to upload: the
    /// document portal's, where only the files the person chose are.
    pub fn share_documents(context: &WebContext) {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        if let Some(doc) = runtime
            .map(|dir| dir.join("doc"))
            .filter(|doc| doc.is_dir())
        {
            context.add_path_to_sandbox(&doc, true);
        }
    }

    /// Asks the portal for files to answer `request` with; `false` when
    /// it cannot be asked, for WebKit to cancel the request.
    pub fn open(&mut self, request: FileChooserRequest) -> bool {
        if self.bus.is_none() && !self.connect() {
            emit(Event::Notice(
                "Uploading needs the desktop's file chooser, and there is no session bus".into(),
            ));
            return false;
        }
        let Some(bus) = &self.bus else { return false };
        let token = format!("danube{}", self.next);
        self.next += 1;
        // Where the portal will answer: the request path is made from the
        // caller's bus name and the token, so the answer is listened for
        // before the call, and cannot arrive first.
        let path = request_path(&bus.unique_name(), &token);
        let options = options(&token, request.select_multiple(), &request.mime_types());
        self.waiting.insert(path.clone(), request);
        let me = self.me.clone();
        let title = Var::Str(String::new());
        let args = Var::Tuple(vec![title, Var::Str("Upload".into()), options]);
        // The portal is often not running yet, and D-Bus starts it (and
        // its backends) for this call, which takes a machine without a GPU
        // most of a minute.
        let open_file = Method {
            dest: PORTAL,
            path: PATH,
            interface: CHOOSER,
            name: "OpenFile",
        };
        bus.call_waiting(&open_file, &args, 120_000, move |reply| {
            let Some(me) = me.upgrade() else { return };
            let Ok(mut me) = me.try_borrow_mut() else {
                return;
            };
            match reply {
                // An older portal names its own path: wait there instead.
                Ok(args) => match args.first() {
                    Some(Arg::Str(handle)) if *handle != path => {
                        if let Some(request) = me.waiting.remove(&path) {
                            me.waiting.insert(handle.clone(), request);
                        }
                    }
                    _ => {}
                },
                Err(error) => {
                    warn!(error, "the file chooser portal is not there");
                    emit(Event::Notice(
                        "The desktop's file chooser did not open".into(),
                    ));
                    if let Some(request) = me.waiting.remove(&path) {
                        request.cancel();
                    }
                }
            }
        });
        true
    }

    fn connect(&mut self) -> bool {
        match Bus::session() {
            Ok(bus) => {
                let me = self.me.clone();
                bus.on_signal_anywhere(PORTAL, REQUEST, move |path, signal, args| {
                    if signal != "Response" {
                        return;
                    }
                    let Some(me) = me.upgrade() else { return };
                    let Ok(mut me) = me.try_borrow_mut() else {
                        return;
                    };
                    if let Some(request) = me.waiting.remove(path) {
                        answer(&request, &args);
                    }
                });
                self.bus = Some(bus);
                true
            }
            Err(error) => {
                warn!(error, "no session bus for the file chooser");
                false
            }
        }
    }
}

/// Answers `request` with the portal's `Response`: (code, results), code 0
/// when the person chose, 1 when they cancelled.
fn answer(request: &FileChooserRequest, args: &[Arg]) {
    let chosen = match (args.first(), args.get(1).and_then(|r| r.get("uris"))) {
        (Some(Arg::U32(0)), Some(Arg::Strings(uris))) => uris
            .iter()
            .filter_map(|uri| file_path(uri))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    debug!(files = chosen.len(), "the file chooser answered");
    if chosen.is_empty() {
        request.cancel();
    } else {
        request.select_files(&chosen);
    }
}
