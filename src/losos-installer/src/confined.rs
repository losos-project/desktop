//! The new system's program that fetches Flathub's catalogue
//! (nixos/modules/flathub-seed.nix), run apart from the live system.
use std::path::Path;
use std::sync::mpsc::Sender;

use crate::install::{Event, command};

/// The program, in a root of its own that has the new system's `/usr`.
pub(crate) struct Confined<'a> {
    pub(crate) root: &'a Path,
}

impl Confined<'_> {
    const PROGRAM: &'static str = "usr/lib/losos/flathub-seed";
    /// The service it runs as.
    const UNIT: &'static str = "losos-flathub-seed.service";
    /// What it may do: use this system's network, for five minutes, since one
    /// can take a connection and then say nothing. The rest is as in
    /// flatpak-flathub-catalogue.service, which does the same later on.
    const LIMITS: [&'static str; 13] = [
        "RuntimeMaxSec=5min",
        "BindReadOnlyPaths=-/etc/resolv.conf",
        "BindReadOnlyPaths=-/etc/ssl/certs/ca-certificates.crt",
        "CapabilityBoundingSet=",
        "NoNewPrivileges=yes",
        "PrivateDevices=yes",
        "PrivateTmp=yes",
        "ProtectControlGroups=yes",
        "ProtectKernelModules=yes",
        "ProtectKernelTunables=yes",
        "RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX",
        "RestrictNamespaces=yes",
        "SystemCallFilter=@system-service",
    ];

    pub(crate) fn run(&self, events: &Sender<Event>) -> Result<(), String> {
        if !self.root.join(Self::PROGRAM).exists() {
            return Err("this release has no program for it".into());
        }
        let root = self.root.display();
        let mut args = vec![
            "--pipe".to_owned(),
            "--wait".to_owned(),
            "--collect".to_owned(),
            "--quiet".to_owned(),
            format!("--unit={}", Self::UNIT),
            format!("--property=RootDirectory={root}"),
            format!("--property=BindReadOnlyPaths={root}/usr/nix/store:/nix/store"),
        ];
        args.extend(Self::LIMITS.map(|limit| format!("--property={limit}")));
        args.push(format!("/{}", Self::PROGRAM));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        command("systemd-run", &args, false, events).map(|_| ())
    }

    /// Stops one that an installer that crashed left running.
    pub(crate) fn stop(events: &Sender<Event>) {
        // As a pattern, it is no error that there is no such unit.
        let unit = format!("{}*", Self::UNIT);
        let _ = command("systemctl", &["stop", &unit], false, events);
    }
}
