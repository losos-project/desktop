//! What an app asks for, and who is asked.

use losos_asking::AppId;

/// One of the person's folders, for one app.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub app: AppId,
    /// Under the home, as in `Music`.
    pub folder: String,
    pub read_only: bool,
}

/// What the person said an app may do with a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Everything,
    Read,
    Nothing,
}

impl Answer {
    /// Whether it lets `place` be had. `None` if the person was asked for
    /// less than this and has to be asked again.
    #[must_use]
    pub fn allows(self, place: &Place) -> Option<bool> {
        match self {
            Self::Everything => Some(true),
            Self::Read if place.read_only => Some(true),
            Self::Read => None,
            Self::Nothing => Some(false),
        }
    }
}

/// Where the person is asked, and where what they said is kept.
pub trait Desk: Send + Sync + 'static {
    fn kept(&self, place: &Place) -> Option<Answer>;
    /// Waits for the answer. There is none if the dialog was closed, could
    /// not be shown, or `is_over`: nobody waits for it any more.
    fn ask(&self, place: &Place, is_over: &dyn Fn() -> bool) -> Option<Answer>;
    fn keep(&self, place: &Place, answer: Answer);
}

/// The app, and the folder under the home.
pub(crate) type Key = (AppId, String);

impl Place {
    pub(crate) fn key(&self) -> Key {
        (self.app.clone(), self.folder.clone())
    }
}
