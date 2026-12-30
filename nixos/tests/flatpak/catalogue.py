# Of flatpak-apps.nix: Flathub's catalogue is fetched once there is a network
# (nixos/modules/flathub-catalogue.nix).
with subtest("Flathub's catalogue waits for a network, and is no failed unit meanwhile"):
    # There is no Flathub here, so a folder takes its place later.
    catalogue = "flatpak-flathub-catalogue.service"
    park = "flatpak-flatpark-catalogue.service"
    machine.succeed("systemctl is-active flatpak-flathub-catalogue.timer", f"systemctl start {catalogue}")
    machine.succeed("systemctl is-active flatpak-flatpark-catalogue.timer", f"systemctl start {park}")
    machine.wait_until_succeeds(f"journalctl -u {catalogue} | grep 'error: '", timeout=120)
    machine.succeed(f"systemctl is-active {catalogue}", f"systemctl is-active {park}")
    machine.succeed(
        "cp -rL /etc/flatpak-probe /var/lib/stand-in && chmod -R u+w /var/lib/stand-in",
        "flatpak build-update-repo /var/lib/stand-in",
        "flatpak remote-modify --system --no-gpg-verify --url=file:///var/lib/stand-in flathub",
    )
    # What a download the Store could not finish leaves, a day later.
    broken = "/var/lib/flatpak/repo/tmp/flatpak-cache-BROKEN"
    machine.succeed(
        f"install -d -m 700 -o flatpak {broken} && install -m 600 -o flatpak /dev/null {broken}/part",
        f"touch -d '2 days ago' {broken}",
    )
    machine.wait_until_succeeds("test -e /var/lib/flatpak/appstream/flathub/x86_64/active", timeout=300)
    machine.fail(f"test -e {broken}")
    machine.wait_until_fails(f"systemctl is-active {catalogue}", timeout=60)
    # FlatPark is its own unit: still trying, and no failed unit.
    machine.succeed(f"systemctl is-active {park}")
    machine.fail("test -e /var/lib/flatpak/appstream/flatpark")

with subtest("a disabled Flathub is not waited for"):
    machine.succeed("flatpak remote-modify --system --disable flathub", f"systemctl start {catalogue}")
    machine.wait_until_fails(f"systemctl is-active {catalogue}", timeout=60)
