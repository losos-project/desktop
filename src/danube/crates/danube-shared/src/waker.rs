//! How WebKit's thread wakes the window's after an event.

/// A channel of one, so that waking again before the window has looked
/// costs nothing.
#[derive(Clone)]
pub struct Waker(async_channel::Sender<()>);

impl Waker {
    /// The waker, and what the window waits on.
    #[must_use]
    pub fn channel() -> (Self, async_channel::Receiver<()>) {
        let (tx, rx) = async_channel::bounded(1);
        (Self(tx), rx)
    }

    /// Asks the window to look at its events.
    pub fn wake(&self) {
        let _ = self.0.try_send(());
    }
}
