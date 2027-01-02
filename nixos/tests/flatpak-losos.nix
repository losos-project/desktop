# The LosOS Flatpak remote (modules/flatpak-losos.nix): it outranks Flathub,
# and images are refused unless the tree's key signed them. Its address does
# not exist in the test, so nothing installs, which must not fail the boot.
#
# Then who may change what came from it (modules/flatpak-losos-rules.nix),
# asked by an administrator at the screen, with apps from a second remote.
{ pkgs, ... }:

let
  other = import ./flatpak-other-remote.nix pkgs;
in
{
  name = "losos-desktop-flatpak-losos";

  nodes.machine =
    { lib, pkgs, ... }:
    {
      imports = [
        ../modules/flatpak-losos.nix
        ../modules/update-source.nix
      ];
      services.losos-update-source = {
        channel = "weekly";
        channels = lib.splitString " " "nightly weekly monthly";
      };
      services.flatpak.enable = true;
      losos.flatpak.url = "https://site.invalid/flatpak";
      losos.flatpak.apps.other = [ "org.example.shipped" ];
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
    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("flatpak-losos.service")

    with subtest("the remote is there, before Flathub, with its key and signatures"):
        remotes = machine.succeed("flatpak remotes --system --columns=name,priority,url")
        print(remotes)
        assert remotes.split()[:3] == ["losos", "2", "oci+https://site.invalid/flatpak/weekly/"], remotes
        config = machine.succeed("cat /var/lib/flatpak/repo/config")
        assert "xa.signature-lookaside=https://site.invalid/flatpak/signatures" in config, config
        machine.succeed("test -s /var/lib/flatpak/repo/losos.trustedkeys.gpg")

    with subtest("the remote follows the update channel, but none unknown or slower than the image's"):
        machine.wait_for_unit("flatpak-losos-channel.path")
        for chosen, followed in [("nightly",) * 2, ("monthly", "weekly"), ("nightly",) * 2, ("daily", "weekly")]:
            machine.succeed(
                "mkdir -p /var/lib/losos",
                f"echo {chosen} > /var/lib/losos/update-channel.new",
                "mv /var/lib/losos/update-channel.new /var/lib/losos/update-channel",
            )
            machine.wait_until_succeeds(
                "flatpak remotes --system --columns=url"
                f" | grep -qx 'oci+https://site.invalid/flatpak/{followed}/'"
            )
        machine.wait_until_succeeds("systemctl is-active flatpak-losos-install.service")

    with subtest("the remote follows a change made while it is given the one before"):
        given = "systemctl show -p ActiveState --value flatpak-losos-channel | grep -x inactive"
        machine.wait_until_succeeds(given)
        machine.succeed(
            "echo nightly > /var/lib/losos/update-channel;"
            " until grep -q flatpak/nightly/ /var/lib/flatpak/repo/config; do :; done;"
            " echo weekly > /var/lib/losos/update-channel"
        )
        machine.wait_until_succeeds(given)
        machine.succeed(
            "flatpak remotes --system --columns=url"
            " | grep -qx 'oci+https://site.invalid/flatpak/weekly/'"
        )

    with subtest("no app has more permissions because of it"):
        machine.fail("test -e /var/lib/flatpak/overrides/global")

    with subtest("the image's own programs come before Flatpaks of the same name"):
        dirs = machine.succeed("su - admin -c 'echo $XDG_DATA_DIRS'").strip().split(":")
        print(dirs)
        system = dirs.index("/run/current-system/sw/share")
        assert system < dirs.index("/var/lib/flatpak/exports/share"), dirs

    with subtest("without a network, derisk's apps are tried again and the boot is fine"):
        machine.succeed("systemctl is-active flatpak-losos-install.service")
        machine.wait_until_succeeds("systemctl show -p Result --value flatpak-losos-runtimes | grep -x success")
        machine.fail("systemctl is-failed flatpak-losos-runtimes.service")
        machine.succeed("systemctl is-active flatpak-losos-runtimes.path")
        machine.succeed("systemctl is-active flatpak-losos-install.timer flatpak-losos-clean.timer")

    def at_the_screen(command):
        """What `command` returns in the administrator's session."""
        machine.execute("rm -f /tmp/status")
        machine.send_chars(f"{command} > /tmp/said 2>&1; echo $? > /tmp/status\n")
        machine.wait_until_succeeds("test -s /tmp/status")
        print(command, machine.succeed("cat /tmp/said"))
        return int(machine.succeed("cat /tmp/status"))

    def flatpak(command):
        return at_the_screen(f"flatpak {command.replace(' ', ' --system --noninteractive ', 1)}")

    def installed(ref):
        listed = machine.succeed("flatpak list --system --all --columns=ref")
        return ref.split("/", 1)[1] in listed.split()

    def polkit(action, ref, origin=None):
        """What polkit answers a program of the administrator's session."""
        details = f"--detail ref {ref}" + (f" --detail origin {origin}" if origin else "")
        status, said = machine.execute(
            "pkcheck --process $(pgrep -u admin -o bash) "
            f"--action-id org.freedesktop.Flatpak.{action} {details} 2>&1"
        )
        print(action, ref, origin, status, said)
        return {0: "yes", 1: "no", 2: "password"}[status]

    machine.wait_until_succeeds("pgrep -u admin bash")
    machine.succeed("systemctl stop flatpak-losos-install flatpak-losos-runtimes.path")
    machine.succeed("flatpak remote-add --system --gpg-import=${other}/key.gpg other file://${other}/repo")
    calculator = "app/org.derisk.calculator/x86_64/stable"
    platform = "runtime/org.freedesktop.Platform/x86_64/26.08"

    with subtest("what the system comes with stays, and comes from the LosOS remote"):
        for kind, ref, other in [("app", calculator, "no"), ("runtime", platform, "password")]:
            assert polkit(f"{kind}-install", ref, "losos") == "yes"
            assert polkit(f"{kind}-update", ref, "losos") == "yes"
            assert polkit(f"{kind}-install", ref, "flathub") == other
            assert polkit(f"{kind}-uninstall", ref) == "no"
        # A runtime can be asked for as part of an app's installation.
        assert polkit("app-install", platform, "flathub") == "password"

    with subtest("nobody changes the remote those come from"):
        def configure(remote):
            return machine.execute(
                "pkcheck --process $(pgrep -u admin -o bash) "
                "--action-id org.freedesktop.Flatpak.configure-remote "
                f"--detail remote {remote} 2>&1"
            )[0]

        before = machine.succeed("cat /var/lib/flatpak/repo/config")
        for change in ["--no-gpg-verify", "--gpg-import=${other}/key.gpg", "--url=oci+https://other.invalid/"]:
            assert at_the_screen(f"flatpak remote-modify --system {change} losos") != 0
        assert at_the_screen("flatpak remote-delete --system --force losos") != 0
        assert machine.succeed("cat /var/lib/flatpak/repo/config") == before
        assert configure("losos") == configure("other") == 1
        # A remote that none of the system's apps come from asks for the password.
        assert configure("flathub") == 2

    with subtest("the rest is as Flatpak has it"):
        assert polkit("runtime-install", "runtime/org.gnome.Platform/x86_64/48", "flathub") == "yes"
        assert polkit("app-uninstall", "Calculator") == "yes"

    with subtest("Flatpak itself goes by it"):
        assert flatpak("install other org.freedesktop.Platform//26.08") != 0
        machine.succeed("flatpak install --system --noninteractive other org.derisk.calculator")
        assert flatpak("install other org.example.hello") == 0
        assert flatpak("uninstall org.example.hello") == 0
        assert flatpak("uninstall org.derisk.calculator") != 0
        assert flatpak("install --reinstall other org.derisk.calculator") != 0
        assert flatpak("uninstall org.freedesktop.Platform//26.08") != 0
        assert installed(calculator)

    with subtest("an app that is a page of Compatibility now goes away"):
        windows = "app/org.derisk.windows/x86_64/stable"
        machine.succeed("flatpak install --system --noninteractive other org.derisk.windows")
        assert installed(windows)
        machine.succeed("systemctl start flatpak-losos-install")
        machine.wait_until_succeeds("! flatpak list --system --columns=application | grep -qx org.derisk.windows")
        assert installed(calculator)
        machine.succeed("systemctl stop flatpak-losos-install")

    with subtest("the system clears away a runtime no app uses, not one in use"):
        machine.succeed("touch -d '2 hours ago' /var/lib/flatpak/.changed")
        machine.succeed("systemctl start --wait flatpak-losos-clean")
        assert installed(platform)
        machine.succeed("flatpak uninstall --system --noninteractive org.derisk.calculator")
        machine.succeed("systemctl start --wait flatpak-losos-clean")
        assert installed(platform)
        machine.succeed("touch -d '2 hours ago' /var/lib/flatpak/.changed")
        machine.succeed("systemctl start --wait flatpak-losos-clean")
        assert not installed(platform)

    with subtest("the top bar hears how far an app of the system is"):
        indicator = machine.succeed("cat /etc/derisk/indicators/app-updates.json")
        assert '"flatpak-losos-app-install.service","flatpak-other-install.service"' in indicator, indicator
        machine.succeed("busctl monitor --json=short org.freedesktop.systemd1 > /run/told 2>/dev/null &")
        version = "org.freedesktop.systemd1 /org/freedesktop/systemd1 org.freedesktop.systemd1.Manager Version"
        machine.wait_until_succeeds(f"busctl get-property {version} && test -s /run/told")
        machine.succeed("systemctl restart flatpak-other-install")
        machine.wait_until_succeeds("flatpak list --system --columns=application | grep -qx org.example.shipped")
        machine.wait_until_succeeds("grep -q \"Updating the system's apps (\" /run/told")
        status = "systemctl show --property=StatusText --value flatpak-other-install"
        machine.wait_until_succeeds(f"test -z \"$({status})\"")
  '';
}
