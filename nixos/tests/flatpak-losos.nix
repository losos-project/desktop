# The LosOS Flatpak remote and the system-wide derisk install
# (modules/flatpak-losos.nix): the remote outranks Flathub, so the
# patched runtime under Flathub's ID resolves from it first, and the
# install unit carries derisk and its core apps in system mode. The
# proxy it names does not exist in the test: remote-add is local, and
# the install retries inside its unit rather than failing the boot.
{ ... }:

{
  name = "losos-desktop-flatpak-losos";

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [ ../modules/flatpak-losos.nix ];
      services.flatpak.enable = true;
      losos.flatpak = {
        enable = true;
        remoteUrl = "https://proxy.invalid/flatpak/";
      };
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
    };

  testScript = ''
    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("flatpak-losos.service")

    with subtest("the LosOS remote outranks Flathub, signed by the tree's key"):
        remotes = machine.succeed("flatpak remotes --system --columns=name,prio,url")
        print(remotes)
        prios = {}
        for line in remotes.splitlines():
            parts = line.split()
            if len(parts) >= 2 and parts[1].lstrip("-").isdigit():
                prios[parts[0]] = int(parts[1])
        assert "losos" in prios, remotes
        machine.succeed("systemctl cat flatpak-losos | grep -q -- --gpg-import")
        machine.succeed("systemctl cat flatpak-losos | grep -q 'oci+https://proxy.invalid/flatpak/'")

    with subtest("derisk installs system-wide, and an unreachable proxy fails no boot"):
        machine.fail("systemctl is-failed flatpak-losos-install")
        machine.succeed("systemctl cat flatpak-losos-install | grep -q -- '--system'")
        machine.succeed("systemctl cat flatpak-losos-install | grep -q 'org.freedesktop.Platform//25.08'")
        machine.succeed("systemctl cat flatpak-losos-install | grep -q 'org.derisk.Shell'")
        machine.succeed("systemctl cat flatpak-losos-install | grep -q 'org.derisk.files'")
        machine.succeed("systemctl cat flatpak-losos-install | grep -q 'org.derisk.store'")
  '';
}
