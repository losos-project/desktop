//! What `derisk installer` asks for, one JSON object a line (`crate::serve`).
use std::path::PathBuf;

use serde_json::Value;

use crate::install::Pin;

/// One request, parsed.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Disks,
    /// The disks to erase and install onto, one or more, and the PIN root is
    /// encrypted with if the person asked for one.
    Install(Vec<PathBuf>, Option<Pin>),
    Reboot,
    PowerOff,
    Report,
    /// With the person's own words to add, which may be empty.
    ReportSend(String),
    ReportCancel,
}

/// Reads one line from the page.
///
/// # Errors
/// Says what is wrong with the line.
pub fn parse_request(line: &str) -> Result<Request, String> {
    let value: Value = serde_json::from_str(line.trim()).map_err(|e| format!("not JSON: {e}"))?;
    match value["method"].as_str() {
        Some("disks") => Ok(Request::Disks),
        Some("install") => {
            let more = value["more"].as_array().into_iter().flatten();
            let disks = std::iter::once(&value["disk"])
                .chain(more)
                .map(|disk| disk.as_str().filter(|d| d.starts_with("/dev/")))
                .map(|disk| disk.map(PathBuf::from))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| "install needs disks under /dev".to_owned())?;
            let pin = value["pin"].as_str().map(|p| Pin(p.to_owned()));
            Ok(Request::Install(disks, pin))
        }
        Some("reboot") => Ok(Request::Reboot),
        Some("power_off") => Ok(Request::PowerOff),
        Some("report") => Ok(Request::Report),
        Some("report_send") => Ok(Request::ReportSend(
            value["note"].as_str().unwrap_or_default().to_owned(),
        )),
        Some("report_cancel") => Ok(Request::ReportCancel),
        other => Err(format!("unknown method {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_install_names_every_disk() {
        let parsed = parse_request(
            r#"{"method":"install","disk":"/dev/vda","more":["/dev/vdb","/dev/vdc"]}"#,
        );
        let disks = ["/dev/vda", "/dev/vdb", "/dev/vdc"].map(PathBuf::from);
        assert_eq!(parsed, Ok(Request::Install(disks.into(), None)));
        // One that is no device refuses the whole request.
        let odd = r#"{"method":"install","disk":"/dev/vda","more":["/dev/vdb","vdc"]}"#;
        assert!(parse_request(odd).is_err());
    }
}
