//! What the person sees while the install runs.
use std::io::{self, Write};
use std::time::{Duration, Instant};

/// Steps as the person sees them, and a progress percentage on one line.
#[derive(Default)]
pub struct Console {
    last: Option<Instant>,
    /// The percentage on screen. A decoder keeps reporting after its input
    /// is all read, and each of those would print 100% again.
    shown: Option<u64>,
}

impl Console {
    pub fn step(&mut self, title: &str) {
        if self.last.take().is_some() {
            println!();
        }
        self.shown = None;
        println!("==> {title}");
    }

    pub fn progress(&mut self, done: u64, total: u64) {
        let now = Instant::now();
        if self
            .last
            .is_some_and(|t| now - t < Duration::from_millis(500))
            && done < total
        {
            return;
        }
        let percent = (done * 100).checked_div(total).unwrap_or(100).min(100);
        if self.shown == Some(percent) {
            return;
        }
        self.last = Some(now);
        self.shown = Some(percent);
        print!("\r    {percent:3}%");
        let _ = io::stdout().flush();
    }
}
