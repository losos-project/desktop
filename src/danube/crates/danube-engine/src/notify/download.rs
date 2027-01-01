//! A download's notification: shown, held back while a call is in flight,
//! and replaced as the file arrives.

use std::time::{Duration, Instant};

use tracing::warn;

use super::card::{notify_args, toast, Card};
use super::{Notifier, PATH, SERVER};
use danube_shared::downloads::DownloadId;
use danube_webkit::Arg;

/// How often a download's progress is shown again.
const EVERY: Duration = Duration::from_secs(1);

impl Notifier {
    /// Shows `card` for `download`, now or as soon as the call before it
    /// has answered.
    pub fn show(&mut self, download: DownloadId, card: Card) {
        if self.served == Some(false) {
            return toast(&card);
        }
        if self.bus.is_none() && !self.connect() {
            return toast(&card);
        }
        let note = self.notes.entry(download).or_default();
        if card.running && note.dismissed {
            return;
        }
        let soon = note.sent.is_some_and(|t| t.elapsed() < EVERY);
        if note.in_flight || (card.running && soon) {
            // Shown when the call in flight answers, or with the next
            // update; a running card that waits too long is only stale.
            note.waiting = Some(card);
            return;
        }
        self.send(download, card);
    }

    fn send(&mut self, download: DownloadId, card: Card) {
        let Some(bus) = &self.bus else { return };
        let note = self.notes.entry(download).or_default();
        note.in_flight = true;
        note.sent = Some(Instant::now());
        note.ended = !card.running;
        let me = self.me.clone();
        let args = notify_args(note.id, &card);
        bus.call(SERVER, PATH, SERVER, "Notify", &args, move |reply| {
            let Some(me) = me.upgrade() else { return };
            let Ok(mut me) = me.try_borrow_mut() else {
                return;
            };
            me.answered(
                download,
                reply.map(|args| match args.first() {
                    Some(Arg::U32(id)) => *id,
                    _ => 0,
                }),
                &card,
            );
        });
    }

    fn answered(&mut self, download: DownloadId, reply: Result<u32, String>, card: &Card) {
        let id = match reply {
            Ok(id) => id,
            Err(error) => {
                // No server owns the name: nothing will, this session.
                warn!(
                    error,
                    "nothing shows notifications; downloads are shown as toasts"
                );
                self.served = Some(false);
                self.notes.clear();
                return toast(card);
            }
        };
        self.served = Some(true);
        let Some(note) = self.notes.get_mut(&download) else {
            return;
        };
        note.id = id;
        note.in_flight = false;
        let due = note.sent.is_none_or(|t| t.elapsed() >= EVERY);
        match note.waiting.take() {
            // The last card is never held back; a running one waits if it
            // would follow this one too soon.
            Some(next) if !next.running || due => self.send(download, next),
            Some(next) => note.waiting = Some(next),
            None if note.ended => {
                self.notes.remove(&download);
            }
            None => {}
        }
    }
}
