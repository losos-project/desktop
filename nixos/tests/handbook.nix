# The handbook's entry (modules/handbook.nix): it opens this documentation in
# a browser that is a Flatpak, which then reads what the page needs, and
# without such a browser it says so and opens the Store.
{ ... }:

{
  name = "losos-desktop-handbook";

  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    {
      imports = [
        ../modules/docs.nix
        ../modules/flatpak.nix
        ../modules/handbook.nix
        ../modules/router.nix
      ];
      options.losos = {
        docs.url = lib.mkOption { default = null; };
        common.branding.mark = lib.mkOption { default = "/logo.png"; };
      };
      config = {
        nixpkgs.overlays = [ (import ../pkgs) ];
        documentation.nixos.enable = false;
        system.nixos.distroName = "Example OS";
        programs.fuse.enable = true;
        xdg.mime.enable = true;
        xdg.portal = {
          enable = true;
          extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
          config.common.default = "gtk";
        };
        environment.etc."flatpak-probe".source = pkgs.callPackage ./flatpak-probe.nix { };
        environment.systemPackages = [
          (pkgs.writeShellScriptBin "derisk" ''echo "derisk $*" >> ~/told'')
        ];
        # As Flatpak writes the entry of a browser. This one writes down where
        # the site is, once it has found the script that the page names.
        environment.etc."browser.desktop".text = ''
          [Desktop Entry]
          Type=Application
          Name=Browser
          MimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;
          Exec=flatpak run --command=sh --file-forwarding org.losos.Probe /var/data/browse @@u %u @@
        '';
        environment.etc."browse".text = ''
          site=''${1#file://}
          site=''${site%/sections/index.html}
          script=$(grep -o 'assets/js/main[^"]*' "$site/index.html")
          test -s "$site/$script" && echo "$site" > /var/data/read
        '';
        users.users.alice = {
          isNormalUser = true;
          uid = 1000;
          linger = true;
        };
      };
    };

  testScript = ''
    import shlex

    session = "export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus; "

    def alice(command):
        return machine.succeed(f"su -l alice -c {shlex.quote(session + command)}")

    apps = "/run/current-system/sw/share/applications"
    data = "~/.var/app/org.losos.Probe/data"

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("user@1000.service")

    with subtest("it is called after the system, and NixOS's manual is not there"):
        machine.succeed(f"grep -qx 'Name=Example OS handbook' {apps}/losos-handbook.desktop")
        machine.succeed(f"test ! -e {apps}/nixos-manual.desktop")

    run = machine.succeed(f"sed -n 's/^Exec=//p' {apps}/losos-handbook.desktop").strip()

    with subtest("without a browser it opens the Store"):
        alice(run)
        alice("grep -qx 'derisk launch org.derisk.store' ~/told && rm ~/told")

    with subtest("a browser from the Store reads the page and what is beside it"):
        alice(
            "flatpak remote-add --user --no-gpg-verify probe file:///etc/flatpak-probe"
            " && flatpak install --user --noninteractive -y probe org.losos.Probe"
        )
        alice(f"mkdir -p ~/.local/share/applications {data} && cp /etc/browse {data}/")
        alice("cp /etc/browser.desktop ~/.local/share/applications/")
        alice(run)
        machine.wait_until_succeeds("cat /home/alice/.var/app/org.losos.Probe/data/read", timeout=60)
        alice("test ! -e ~/told")
  '';
}
