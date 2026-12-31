# The LosOS app as the image has it (modules/losos-app.nix), with a stand-in
# for its remote: it installs itself, without that remote's runtime, nobody at
# the screen can remove it, and the boxes it syncs are where a person finds
# them.
{ pkgs, ... }:

let
  app = "us.dasmat.losos.companion";
in
{
  name = "losos-desktop-losos-app";

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
      probe = pkgs.callPackage ./flatpak-probe.nix { };
      # The probe again, under the app's ID. It says that its name is LosOS,
      # as the app does, which polkit is told in place of the ID.
      repo = pkgs.runCommand "losos-app-repo" { nativeBuildInputs = [ pkgs.flatpak ]; } ''
        export HOME=$TMPDIR
        cp -r --no-preserve=mode ${probe} $out
        runtime=org.losos.MiniPlatform/x86_64/1
        mkdir -p app/export app/files/share/app-info/xmls
        printf '[Application]\nname=${app}\nruntime=%s\nsdk=%s\ncommand=sh\n[Context]\nfilesystems=~/LosOS boxes:create;\n' \
          $runtime $runtime > app/metadata
        gzip > app/files/share/app-info/xmls/${app}.xml.gz <<'EOF'
        <components version="0.8"><component type="desktop-application">
          <id>${app}</id><name>LosOS</name>
        </component></components>
        EOF
        flatpak build-export --disable-sandbox $out app stable
        flatpak build-update-repo $out
      '';
    in
    {
      imports = [
        ../modules/flatpak-losos.nix
        ../modules/flatpak-sandbox.nix
        ../modules/update-source.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      services.losos-update-source.channels = [ "nightly" ];
      services.flatpak.enable = true;
      losos.flatpak.url = "https://site.invalid/flatpak";
      environment.etc."losos-app-repo".source = repo;
      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      services.getty.autologinUser = "admin";
      users.users.admin = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
      };
    };

  testScript = ''
    import shlex

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("flatpak-losos-app.service")

    def at_the_screen(command):
        """What `command` returns in the administrator's session."""
        machine.succeed(
            "rm -f /tmp/status /tmp/said",
            f"echo {shlex.quote(f'({command}) > /tmp/said 2>&1; echo $? > /tmp/status')} > /tmp/do",
        )
        machine.send_chars("sh /tmp/do\n")
        machine.wait_until_succeeds("test -s /tmp/status")
        print(command, machine.succeed("cat /tmp/said"))
        return int(machine.succeed("cat /tmp/status"))

    with subtest("its remote is there with its key, and gives no app its runtime"):
        config = machine.succeed("cat /var/lib/flatpak/repo/config")
        remote = config.split('[remote "losos-app"]')[1].split("[")[0]
        assert "url=https://losos.dasmat.us/flatpak/repo" in remote, config
        assert "gpg-verify=true" in remote and "xa.nodeps=true" in remote, config
        machine.succeed("test -s /var/lib/flatpak/repo/losos-app.trustedkeys.gpg")

    with subtest("without a network it is tried again and the boot is fine"):
        machine.succeed("systemctl is-active flatpak-losos-app-install.service")
        machine.succeed("systemctl is-active flatpak-losos-app-install.timer")

    with subtest("it installs itself once its remote answers"):
        machine.succeed(
            "systemctl stop flatpak-losos-app-install flatpak-losos-runtimes.path",
            "flatpak remote-modify --system --no-gpg-verify --url=file:///etc/losos-app-repo losos-app",
            "flatpak remote-add --system --no-gpg-verify --prio=1 probe file:///etc/losos-app-repo",
            "systemctl start flatpak-losos-app-install",
        )
        machine.wait_until_succeeds("flatpak list --system --app --columns=application | grep -qx ${app}")
        origins = machine.succeed("flatpak list --system --all --columns=application,origin")
        print(origins)
        assert ["${app}", "losos-app"] in [line.split() for line in origins.splitlines()], origins
        assert ["org.losos.MiniPlatform", "probe"] in [line.split() for line in origins.splitlines()], origins

    with subtest("nobody at the screen can remove it, by whatever name it has"):
        machine.wait_until_succeeds("pgrep -u admin bash")
        machine.succeed("flatpak install --system --noninteractive probe org.losos.Probe")
        assert at_the_screen("flatpak uninstall --system --noninteractive org.losos.Probe") == 0
        assert at_the_screen("flatpak uninstall --system --noninteractive ${app}") != 0
        assert at_the_screen("flatpak install --system --noninteractive --reinstall probe ${app}") != 0
        machine.succeed("flatpak list --system --app --columns=application,origin | grep -qP '^${app}\tlosos-app$'")

    with subtest("the boxes it syncs are in the person's home, and it sees no other file there"):
        machine.succeed("echo private > /home/admin/letter")
        inside = "test ! -e ~/letter && echo synced > ~/'LosOS boxes'/file"
        assert at_the_screen(f"flatpak run --command=sh ${app} -c {shlex.quote(inside)}") == 0
        machine.succeed("grep -qx synced '/home/admin/LosOS boxes/file'")

    with subtest("the session can start it in the background, as the portal has it do"):
        machine.succeed(
            "install -d -o admin /home/admin/.config/autostart",
            "printf '%s\\n' '[Desktop Entry]' Type=Application Name=LosOS X-Flatpak=${app}"
            " 'Exec=flatpak run --command=sh ${app} --tray'"
            " > /home/admin/.config/autostart/${app}.desktop",
        )
        assert at_the_screen("systemctl --user daemon-reload") == 0
        assert at_the_screen("systemctl --user cat 'app-${app}@autostart.service'") == 0
  '';
}
