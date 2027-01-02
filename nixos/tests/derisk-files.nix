# Whether derisk's root services may start from its Flatpak
# (modules/derisk-files.nix): the lososd plugin, run by its unit in front of a
# real installation, with a remote and a key made for the test. What each
# finding leads to, plugins/derisk-files/tests has in full.
{ pkgs, ... }:

let
  remote = import ./derisk-files-remote.nix pkgs;
  other = import ./flatpak-other-remote.nix pkgs;
in
{
  name = "losos-desktop-derisk-files";
  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    {
      imports = [
        ../modules/derisk-files.nix
        ../modules/flatpak-losos.nix
        ../modules/update-source.nix
      ];
      nixpkgs.overlays = [
        (import ../pkgs)
        (final: _: {
          derisk = final.runCommand "derisk" { } ''
            mkdir -p $out/share/derisk
            echo 100 > $out/share/derisk/built
          '';
        })
      ];
      services.losos-update-source.channels = [ "nightly" ];
      services.flatpak.enable = true;
      losos.flatpak = {
        url = "https://site.invalid/flatpak";
        key = "${remote}/key.asc";
      };
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      systemd.defaultUnit = "graphical.target";
      virtualisation = {
        cores = 2;
        diskSize = 2048;
      };
    };

  testScript = ''
    shell = "/var/lib/flatpak/app/org.derisk.Shell/x86_64/stable"

    def check():
        """Runs the check again, and gives its answer and what it logged."""
        since = machine.succeed("journalctl -n1 -o json | sed 's/.*__CURSOR\":\"\\([^\"]*\\).*/\\1/'").strip()
        # Asked more often than systemd lets a unit start by itself.
        machine.succeed("systemctl reset-failed losos-derisk-files", "systemctl restart losos-derisk-files")
        answer = machine.execute("cat /run/losos-derisk/files")[1].strip()
        log = machine.succeed(f"journalctl -u losos-derisk-files --after-cursor='{since}' -o cat")
        print(answer, log)
        return answer, log

    def refused(why):
        answer, log = check()
        assert answer == "" and why in log, (answer, log)

    def taken():
        commit = machine.succeed(f"readlink {shell}/active").strip()
        answer, _ = check()
        assert answer == f"{shell}/{commit}/files", answer

    machine.wait_for_unit("graphical.target")

    with subtest("without the Flatpak there is no answer and no failed unit"):
        machine.succeed("systemctl is-active losos-derisk-files")
        machine.fail("test -e /run/losos-derisk/files")
        machine.wait_for_unit("flatpak-losos.service")
        machine.succeed("systemctl stop flatpak-losos-install.timer flatpak-losos-install")
        refused("is missing")

    with subtest("derisk's Flatpak is the answer, for everyone to read and root to write"):
        machine.succeed(
            "flatpak remote-modify --system --url=file://${remote}/current losos",
            "flatpak install --system --noninteractive losos org.derisk.Shell",
        )
        taken()
        assert machine.succeed("stat -c '%a %U' /run/losos-derisk/files /run/losos-derisk").split() == [
            "644", "root", "755", "root"
        ]

    with subtest("not when somebody else can change it"):
        machine.succeed(f"chmod g+w {shell}")
        refused("not only root can change")
        machine.succeed(f"chmod g-w {shell}")
        taken()

    with subtest("not when the remote has another key, or checks none"):
        keyring = "/var/lib/flatpak/repo/losos.trustedkeys.gpg"
        machine.succeed(
            f"cp {keyring} /root/keyring",
            "flatpak remote-modify --system --gpg-import=${other}/key.gpg losos",
        )
        refused("key is not the image's")
        machine.succeed(f"cp /root/keyring {keyring}")
        taken()
        machine.succeed("flatpak remote-modify --system --no-gpg-verify losos")
        refused("signatures of the remote losos are not checked")
        machine.succeed("flatpak remote-modify --system --gpg-verify losos")
        taken()

    with subtest("not when it is older than the image's"):
        machine.succeed(
            "flatpak remote-modify --system --url=file://${remote}/old losos",
            "flatpak update --system --noninteractive org.derisk.Shell",
            f"grep -x 50 {shell}/active/files/share/derisk/built",
        )
        refused("older than the image's copy")
  '';
}
