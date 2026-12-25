//! The machine's configuration file.

use std::path::PathBuf;

/// The machine's configuration: `key value...` lines, `#` comments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    /// OpenSSH's sftp-server, which serves a volume to the host.
    pub sftp_server: Option<PathBuf>,
    /// How long the machine waits with nothing plugged in before it
    /// powers off, in seconds; none to stay up.
    pub idle: Option<u64>,
    /// Programs kept running, each a command line.
    pub run: Vec<Vec<String>>,
    /// The state disk and where it goes.
    pub state_disk: Option<(PathBuf, PathBuf)>,
    /// Where network shares are kept, for the shares machine.
    pub shares: Option<PathBuf>,
    /// The network card by its MAC, its address and router, and the DNS
    /// server, for the shares machine; the files machine has none.
    pub link: Option<(String, String, String)>,
    pub nameserver: Option<String>,
}

impl Config {
    /// Reads the configuration.
    ///
    /// # Errors
    /// With the first line that is not a setting, a comment or blank.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut config = Config::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let words: Vec<&str> = line.split_whitespace().collect();
            let bad = || format!("line {}: {line}", number + 1);
            match words.as_slice() {
                ["sftp-server", path] => config.sftp_server = Some(path.into()),
                ["idle", seconds] => config.idle = Some(seconds.parse().map_err(|_| bad())?),
                ["state-disk", device, path] => {
                    config.state_disk = Some((device.into(), path.into()));
                }
                ["shares", path] => config.shares = Some(path.into()),
                ["link", mac, address, router] => {
                    config.link = Some((mac.to_lowercase(), (*address).into(), (*router).into()));
                }
                ["nameserver", address] => config.nameserver = Some((*address).into()),
                ["run", command @ ..] if !command.is_empty() => config
                    .run
                    .push(command.iter().map(|w| (*w).to_owned()).collect()),
                _ => return Err(bad()),
            }
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_configuration() {
        let config = Config::parse(
            "sftp-server /bin/sftp-server\nidle 300\nrun losos-vm-call serve 5100 losos-filesd list\n",
        )
        .unwrap();
        assert_eq!(config.idle, Some(300));
        assert_eq!(config.run.len(), 1);
        assert!(Config::parse("idle soon").is_err());
    }
}
