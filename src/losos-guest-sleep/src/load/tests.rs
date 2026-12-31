use super::*;

impl Load {
    fn after(self, seconds: u64, worked: u64, written: u64) -> Self {
        Self {
            at: self.at + Duration::from_secs(seconds),
            worked: self.worked + Duration::from_secs(worked),
            written: self.written + written,
        }
    }
}

#[test]
fn a_download_or_a_calculation_is_work() {
    let before = Load {
        at: Instant::now(),
        worked: Duration::from_mins(15),
        written: 5_000_000_000,
    };
    let idle = before.after(330, 20, 9_000_000);
    assert!(idle.is_idle_since(&before));
    let calculates = before.after(330, 200, 0);
    assert!(!calculates.is_idle_since(&before));
    let downloads = before.after(330, 20, 400_000_000);
    assert!(!downloads.is_idle_since(&before));
    assert_eq!(
        downloads.since(&before),
        "in 330 s it kept a processor busy for 20 s and wrote 400 MB"
    );
}

#[test]
fn a_process_that_ended_took_its_count_along() {
    let before = Load {
        at: Instant::now(),
        worked: Duration::ZERO,
        written: 5_000_000_000,
    };
    let after = Load {
        written: 10,
        ..before.after(330, 1, 0)
    };
    assert!(after.is_idle_since(&before));
}
