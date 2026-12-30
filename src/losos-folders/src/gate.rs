//! Who may go on: a request about a folder the person was not asked about yet
//! waits for them.

use std::sync::Arc;
use std::thread;

use fuser::{Errno, INodeNo, Request};

use crate::caller::Caller;
use crate::real::Outcome;
use crate::settle::Settle;
use crate::view::{Access, View};

/// The file system. A clone of the view goes to each thread that waits.
pub struct Folders(Arc<View>);

impl Folders {
    #[must_use]
    pub fn new(view: View) -> Self {
        Self(Arc::new(view))
    }

    pub(crate) fn view(&self) -> &View {
        &self.0
    }

    /// Answers with what `work` comes to, once the app may have everything in `about`. A request
    /// that waits for the person does so on a thread of its own, and the
    /// others go on.
    pub(crate) fn answer<T, R: Settle<T>, const N: usize>(
        &self,
        request: &Request,
        about: [INodeNo; N],
        reply: R,
        work: impl FnOnce(&View) -> Outcome<T> + Send + 'static,
    ) {
        let mut questions = Vec::new();
        for number in about {
            match self.0.access(number.0) {
                Access::Open => {}
                Access::Shut => return reply.refuse(Errno::EACCES),
                Access::Ask(place) => questions.push(place),
            }
        }
        if questions.is_empty() {
            return reply.settle(work(&self.0));
        }
        let (view, caller) = (Arc::clone(&self.0), Caller(request.pid()));
        // Without a thread the reply is dropped, which is an error to the app.
        let _ = thread::Builder::new().spawn(move || {
            if questions
                .iter()
                .all(|place| view.answers().settle(place, caller))
            {
                reply.settle(work(&view));
            } else {
                reply.refuse(Errno::EACCES);
            }
        });
    }
}
