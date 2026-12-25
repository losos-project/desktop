//! The person's choice, as the host keeps it: `provider`, which anyone may
//! read, and `tunnel.conf`, root's alone, since it holds the private key.
//! While `tunnel.conf` is there a VPN is set, whether or not it works.

use std::fs::{OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

use crate::{Provider, Tunnel, PROVIDER_FILE, STATE_DIR, TUNNEL_FILE};

pub struct Choice {
    dir: PathBuf,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            dir: PathBuf::from(STATE_DIR),
        }
    }
}

impl Choice {
    /// The provider set, or None. A choice that cannot be read is an error,
    /// not "none": the caller would be told no VPN is set.
    ///
    /// # Errors
    /// When the file is there and is not a provider's name to this user.
    pub fn provider(&self) -> io::Result<Option<Provider>> {
        match std::fs::read_to_string(self.dir.join(PROVIDER_FILE)) {
            Ok(text) => text.trim().parse().map(Some).map_err(io::Error::other),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The tunnel file, for root.
    #[must_use]
    pub fn tunnel(&self) -> Option<Tunnel> {
        let text = std::fs::read_to_string(self.dir.join(TUNNEL_FILE)).ok()?;
        Tunnel::parse(&text).ok()
    }

    /// # Errors
    /// When a file cannot be written.
    pub fn keep(&self, provider: Provider, tunnel: &Tunnel) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::set_permissions(&self.dir, Permissions::from_mode(0o711))?;
        self.write(TUNNEL_FILE, 0o600, &tunnel.render())?;
        self.write(PROVIDER_FILE, 0o644, &format!("{}\n", provider.id()))
    }

    /// # Errors
    /// When a file is still there, and the VPN with it.
    pub fn forget(&self) -> io::Result<()> {
        for name in [TUNNEL_FILE, PROVIDER_FILE] {
            match std::fs::remove_file(self.dir.join(name)) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }

    fn write(&self, name: &str, mode: u32, text: &str) -> io::Result<()> {
        let path = self.dir.join(name);
        let partial = path.with_extension("new");
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&partial)?;
        file.write_all(text.as_bytes())?;
        file.set_permissions(Permissions::from_mode(mode))?;
        std::fs::rename(&partial, &path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "[Interface]\n\
        PrivateKey = yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=\n\
        Address = 10.64.0.2/32\n\
        [Peer]\n\
        PublicKey = xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=\n\
        AllowedIPs = 0.0.0.0/0\n\
        Endpoint = 192.0.2.1:51820\n";

    #[test]
    fn anyone_may_read_the_provider_and_nobody_the_key() {
        let dir = std::env::temp_dir().join(format!("losos-vpn-choice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let choice = Choice { dir: dir.clone() };
        assert_eq!(choice.provider().unwrap(), None);
        choice.forget().unwrap();

        let tunnel = Tunnel::parse(FILE).unwrap();
        choice.keep(Provider::Mullvad, &tunnel).unwrap();
        let mode = |path: PathBuf| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(dir.clone()), 0o711);
        assert_eq!(mode(dir.join(PROVIDER_FILE)), 0o644);
        assert_eq!(mode(dir.join(TUNNEL_FILE)), 0o600);
        assert_eq!(choice.provider().unwrap(), Some(Provider::Mullvad));
        assert!(choice.tunnel().is_some());

        choice.forget().unwrap();
        assert_eq!(choice.provider().unwrap(), None);
        assert!(choice.tunnel().is_none());

        // Neither one that cannot be read nor one that says nothing known
        // is "no VPN".
        std::fs::create_dir(dir.join(PROVIDER_FILE)).unwrap();
        assert!(choice.provider().is_err());
        std::fs::remove_dir(dir.join(PROVIDER_FILE)).unwrap();
        std::fs::write(dir.join(PROVIDER_FILE), "nobody\n").unwrap();
        assert!(choice.provider().is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
