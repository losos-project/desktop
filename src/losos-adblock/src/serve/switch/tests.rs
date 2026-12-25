//! Which choice wins, and what turning it on and off keeps.

use super::*;

#[test]
fn the_persons_choice_wins_and_off_must_be_chosen() {
    let dir = std::env::temp_dir().join(format!("losos-adblock-switch-{}", std::process::id()));
    let paths = Paths {
        config: dir.join("etc"),
        state: dir.join("var"),
    };
    fs::create_dir_all(&paths.config).unwrap();
    fs::create_dir_all(&paths.state).unwrap();
    let mut switch = Switch::new(&paths);
    switch.overridden = dir.join("upstreams-forced");
    fs::write(
        paths.config.join("encrypted-dns"),
        "https://dns.example/q 192.0.2.1\n",
    )
    .unwrap();
    // No default and no choice: off.
    assert!(switch.read().is_none());
    fs::write(paths.config.join("encrypted-dns-default"), "on\n").unwrap();
    assert_eq!(switch.read().unwrap().servers.len(), 1);
    switch.set(Mode::Off).unwrap();
    assert!(switch.read().is_none());
    // Servers of the person's own survive turning it on and off.
    fs::write(
        &switch.own,
        "off\ntls://dot.example 192.0.2.2\ntls://dot2.example 192.0.2.3\n",
    )
    .unwrap();
    switch.set(Mode::Strict).unwrap();
    let encrypted = switch.read().unwrap();
    assert!(encrypted.strict);
    assert_eq!(encrypted.servers.len(), 2);
    assert_eq!(encrypted.servers[0].url, "tls://dot.example");
    switch.set(Mode::On).unwrap();
    assert!(!switch.read().unwrap().strict);
    // On with nothing to ask is on, and fails, rather than plain.
    fs::write(paths.config.join("encrypted-dns"), "").unwrap();
    fs::write(&switch.own, "on\n").unwrap();
    assert_eq!(switch.read().unwrap().servers.len(), 0);
    // The runtime override stands encrypted DNS aside.
    fs::write(&switch.overridden, "").unwrap();
    assert!(switch.read().is_none());
    fs::remove_dir_all(&dir).unwrap();
}
