# A part of flatpak-apps.nix's test script.
with subtest("an app that may use the network finds a box on it, and no other app does"):
    box.wait_for_unit("systemd-resolved.service")
    machine.wait_until_succeeds("resolvectl query -p mdns --type=PTR _losos._tcp.local", timeout=120)
    asks = f"flatpak run %s --command=nearby org.losos.Probe {address}"
    said = alice(asks % "--share=network")
    assert "found=1" in said, said
    said = alice(asks % "--unshare=network")
    assert "answers=0" in said, said
