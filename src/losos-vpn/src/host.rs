//! The host's commands: the provider a person set, and starting sys-vpn.

use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::process::{Command, Stdio};

use miette::{miette, IntoDiagnostic, Result, WrapErr};

use losos_vpn::{Choice, Provider, Tunnel};

/// The unit `set` and `off` start and stop.
const TARGET: &str = "losos-vpn.target";
/// What holds the network machine to the VPN (vpn-hold.nix).
const HOLD: &str = "/run/losos-net/vpn";
const MACHINE_UNIT: &str = "losos-service-machine-sys-vpn.service";

pub fn providers() {
    for p in Provider::ALL {
        println!("{}  {}", p.id(), p.name());
        println!("    run by     {}", p.operator());
        println!("    owned by   {}", p.owners());
        println!("    WireGuard  {}", p.config_page());
        for s in p.sources() {
            println!("    source     {s}");
        }
    }
}

pub fn status() -> Result<()> {
    let choice = Choice::default();
    let provider = choice
        .provider()
        .into_diagnostic()
        .wrap_err("cannot tell which VPN is set")?;
    let Some(provider) = provider else {
        println!("vpn=none");
        return Ok(());
    };
    println!("vpn={}", provider.id());
    // Root's alone; another user sees only which provider.
    if let Some(t) = choice.tunnel() {
        println!("endpoint={}", t.peer.endpoint());
    }
    println!(
        "machine={}",
        if machine_runs() { "running" } else { "stopped" }
    );
    Ok(())
}

fn machine_runs() -> bool {
    Command::new("systemctl")
        .args(["is-active", "--quiet", MACHINE_UNIT])
        .status()
        .is_ok_and(|s| s.success())
}

/// Has losos-admin-call run this command again as root when it is not root
/// already, with `input` to read, and exits with its status.
pub fn as_root(args: &[&str], input: Stdio) -> Result<()> {
    let uid = std::fs::metadata("/proc/self")
        .map(|m| m.uid())
        .into_diagnostic()?;
    if uid == 0 {
        return Ok(());
    }
    let status = Command::new("losos-admin-call")
        .args(["call", "losos-vpn"])
        .args(args)
        .stdin(input)
        .status()
        .into_diagnostic()
        .wrap_err("cannot run losos-admin-call")?;
    std::process::exit(status.code().unwrap_or(1));
}

fn read_tunnel(provider: &str) -> Result<(Provider, Tunnel)> {
    let provider: Provider = provider.parse().map_err(|e: String| miette!(e))?;
    let mut text = String::new();
    std::io::stdin()
        .take(64 * 1024)
        .read_to_string(&mut text)
        .into_diagnostic()
        .wrap_err("cannot read the WireGuard file on stdin")?;
    let tunnel = Tunnel::parse(&text).map_err(|e| miette!("{}'s file: {e}", provider.name()))?;
    Ok((provider, tunnel))
}

pub fn check(provider: &str) -> Result<()> {
    let (provider, tunnel) = read_tunnel(provider)?;
    println!(
        "{}: endpoint {}, address {}",
        provider.name(),
        tunnel.peer.endpoint(),
        tunnel
            .addresses
            .iter()
            .map(|(a, p)| format!("{a}/{p}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

pub fn set(provider: &str) -> Result<()> {
    let (provider, tunnel) = read_tunnel(provider)?;
    Choice::default()
        .keep(provider, &tunnel)
        .into_diagnostic()
        .wrap_err("cannot keep the WireGuard file")?;
    // A disposable machine: a new one, with the new file, every time. The
    // target only wants its units, so it starts whether or not they do.
    systemctl(&["restart", TARGET])?;
    if !machine_runs() {
        return Err(miette!(
            "{} is set, but sys-vpn did not start, so nothing reaches the internet. \
             `losos-vpn off` turns the VPN off; `systemctl list-units --failed` names what failed",
            provider.name()
        ));
    }
    println!("{} through {}", provider.name(), tunnel.peer.endpoint());
    Ok(())
}

pub fn off() -> Result<()> {
    // Before the target stops: losos-vpn-hold goes by the file (vpn.nix).
    Choice::default()
        .forget()
        .into_diagnostic()
        .wrap_err("cannot forget the VPN")?;
    systemctl(&["stop", TARGET, "losos-vpn-hold.service"])?;
    // losos-vpn-hold takes it away as it stops, unless it had stopped before.
    if std::path::Path::new(HOLD).exists() {
        std::fs::remove_file(HOLD).into_diagnostic()?;
    }
    Ok(())
}

fn systemctl(args: &[&str]) -> Result<()> {
    let ok = Command::new("systemctl")
        .args(args)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(miette!("systemctl {} failed", args.join(" ")))
    }
}
