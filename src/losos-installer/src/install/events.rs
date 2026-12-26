//! What an install says as it goes: its steps, what they print, and the
//! sentence for one that failed.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Partition,
    Mount,
    Download,
    Catalogue,
    Encrypt,
    Spread,
    Finish,
}

impl Step {
    /// Every step there is; [`super::Plan::steps`] says which an install takes.
    pub const ALL: [Step; 7] = [
        Step::Partition,
        Step::Mount,
        Step::Download,
        Step::Catalogue,
        Step::Encrypt,
        Step::Spread,
        Step::Finish,
    ];

    /// What the installer's page says while this step runs.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Step::Partition => "Partitioning the disk",
            Step::Mount => "Mounting the new boot partition",
            Step::Download => "Downloading and writing the system",
            Step::Catalogue => "Fetching the Store's catalogue",
            Step::Encrypt => "Encrypting the system's data",
            Step::Spread => "Joining the disks",
            Step::Finish => "Finishing",
        }
    }
}

#[derive(Debug)]
pub enum Event {
    Step(Step),
    Line(String),
    /// Root's recovery key, to show the person once and never log.
    RecoveryKey(String),
    Finished(Result<(), String>),
}

/// What the failure page should say. Tool names and HTTP statuses stay in
/// the log underneath; the sentence on the page is the one a person acts on.
///
/// `disk_untouched` is true only when the failure happened before the
/// partition table was wiped.
#[must_use]
pub fn explain_failure(raw: &str, disk_untouched: bool) -> String {
    if raw.starts_with("The update server") || raw.starts_with("The system was not written") {
        return raw.to_owned();
    }
    let network = raw.contains("oras failed")
        || raw.contains("curl failed")
        || raw.contains("aria2")
        || raw.contains("systemd-sysupdate")
        || raw.contains("402")
        || raw.contains("registry has no image");
    if !network {
        return raw.to_owned();
    }
    if disk_untouched {
        "The update server could not be reached or refused the download, so nothing on the disk was changed. Check the network and try again.".into()
    } else {
        "The system was not written. The disk was partitioned, and the download then failed. Check the network and try again.".into()
    }
}
