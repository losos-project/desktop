# The Flathub and FlatPark remotes the image adds at boot (flatpak.nix):
# Flathub first, each catalogue fetched on its own (flathub-catalogue.nix).
{ ... }:

{
  name = "losos-desktop-flatpak-remotes";

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/flatpak.nix ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      environment.etc."flatpak-probe".source = pkgs.callPackage ./flatpak-probe.nix { };
    };

  testScript = ''
    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("flatpak-flathub.service")
    machine.wait_for_unit("flatpak-flatpark.service")

    with subtest("Flathub is the primary remote, FlatPark the alternative"):
        remotes = machine.succeed("flatpak remotes --system --columns=name,prio")
        print(remotes)
        prios = {}
        for line in remotes.splitlines():
            parts = line.split()
            if len(parts) >= 2 and parts[1].lstrip("-").isdigit():
                prios[parts[0]] = int(parts[1])
        assert prios.get("flathub", 0) > prios.get("flatpark", 0), remotes
        for unit in ("flatpak-flathub", "flatpak-flatpark"):
            machine.succeed(f"systemctl show -p PrivateNetwork --value {unit} | grep -qx yes")

    with subtest("each catalogue is its own unit, and neither fails the boot"):
        for remote in ("flathub", "flatpark"):
            machine.succeed(f"systemctl is-active flatpak-{remote}-catalogue.timer")
            machine.fail(f"systemctl is-failed flatpak-{remote}-catalogue")
            machine.succeed(f"systemctl start flatpak-{remote}-catalogue")
            machine.succeed(f"systemctl is-active flatpak-{remote}-catalogue")

        machine.succeed(
            "cp -rL /etc/flatpak-probe /var/lib/stand-in && chmod -R u+w /var/lib/stand-in",
            "flatpak build-update-repo /var/lib/stand-in",
            "flatpak remote-modify --system --no-gpg-verify --url=file:///var/lib/stand-in flathub",
        )
        machine.wait_until_succeeds(
            "test -e /var/lib/flatpak/appstream/flathub/x86_64/active", timeout=300
        )
        machine.wait_until_fails("systemctl is-active flatpak-flathub-catalogue", timeout=60)
        machine.fail("test -e /var/lib/flatpak/appstream/flatpark")
        machine.succeed("systemctl is-active flatpak-flatpark-catalogue")

        machine.succeed(
            "flatpak remote-modify --system --no-gpg-verify --url=file:///var/lib/stand-in flatpark",
            "systemctl restart flatpak-flatpark-catalogue",
        )
        machine.wait_until_succeeds(
            "test -e /var/lib/flatpak/appstream/flatpark/x86_64/active", timeout=300
        )
        machine.wait_until_fails("systemctl is-active flatpak-flatpark-catalogue", timeout=60)

    with subtest("a disabled remote is not waited for"):
        machine.succeed(
            "flatpak remote-modify --system --disable flatpark",
            "systemctl start flatpak-flatpark-catalogue",
        )
        machine.wait_until_fails("systemctl is-active flatpak-flatpark-catalogue", timeout=60)
  '';
}
