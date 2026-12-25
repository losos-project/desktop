//! Where the settings, the secrets and what the runs keep are.

use std::{io, path::PathBuf};

use super::{load, save, Config, Secrets};

/// Where everything is.
#[derive(Clone, Debug)]
pub struct Paths {
    /// The home being backed up.
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME/losos-backup`.
    pub config: PathBuf,
    /// `$XDG_STATE_HOME/losos-backup`.
    pub state: PathBuf,
}

impl Paths {
    /// The paths from `$HOME` and the XDG variables, or `None` without a
    /// home.
    pub fn from_env() -> Option<Self> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let xdg = |var: &str, default: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(default))
                .join("losos-backup")
        };
        Some(Self {
            config: xdg("XDG_CONFIG_HOME", ".config"),
            state: xdg("XDG_STATE_HOME", ".local/state"),
            home,
        })
    }

    /// The settings.
    pub fn config_file(&self) -> PathBuf {
        self.config.join("config.json")
    }

    /// The secrets.
    pub fn secrets_file(&self) -> PathBuf {
        self.config.join("secrets.json")
    }

    /// The box's certificate, PEM, as fetched when the box was chosen. git
    /// reads it as its CA file too.
    pub fn cert_file(&self) -> PathBuf {
        self.config.join("box.pem")
    }

    /// More paths to leave out, one per line, relative to the home.
    pub fn exclude_file(&self) -> PathBuf {
        self.config.join("exclude")
    }

    /// What was uploaded to LosOS cloud.
    pub fn index_file(&self) -> PathBuf {
        self.state.join("files.json")
    }

    /// The names repositories got in LosOS Git.
    pub fn repos_file(&self) -> PathBuf {
        self.state.join("repos.json")
    }

    /// The last run's report.
    pub fn report_file(&self) -> PathBuf {
        self.state.join("last.json")
    }

    /// Held while a run is going.
    pub fn lock_file(&self) -> PathBuf {
        self.state.join("lock")
    }

    /// Reads the settings, or the defaults when there are none yet.
    pub fn load_config(&self) -> io::Result<Config> {
        load(&self.config_file())
    }

    /// Writes the settings.
    pub fn save_config(&self, config: &Config) -> io::Result<()> {
        save(&self.config_file(), config, false)
    }

    /// Reads the secrets.
    pub fn load_secrets(&self) -> io::Result<Secrets> {
        load(&self.secrets_file())
    }

    /// Writes the secrets, readable by the person alone.
    pub fn save_secrets(&self, secrets: &Secrets) -> io::Result<()> {
        save(&self.secrets_file(), secrets, true)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt};

    use super::*;

    #[test]
    fn keeps_the_secrets_to_their_owner() {
        let dir = std::env::temp_dir().join(format!("losos-backup-test-{}", std::process::id()));
        let paths = Paths {
            home: dir.clone(),
            config: dir.join("config"),
            state: dir.join("state"),
        };
        assert_eq!(paths.load_config().unwrap(), Config::default());
        let secrets = Secrets {
            cloud: Some("app-password".into()),
            git: None,
        };
        paths.save_secrets(&secrets).unwrap();
        assert_eq!(paths.load_secrets().unwrap(), secrets);
        let mode = fs::metadata(paths.secrets_file())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        fs::remove_dir_all(dir).unwrap();
    }
}
