# The portal machine (portal-machine.nix, docs/portal-machine.md), from
# request to file. The host's person asks for a file through the host's
# backend; then an app in another machine asks, gets a copy of the file
# picked for it, and saves it, which must change the file on the host; and
# the portal machine stops once nothing has asked for a while.
#
# Nobody is at the screen to click, so in the portal machine a stand-in
# takes GTK's backend's name before GTK's own could be started, and picks
# a fixed file each time, writing the title it was shown into the
# person's home, which the machine shares with the host. It takes derisk's
# name too, writes down how a screenshot was asked for, and gives none.
# Everything else is what a PC runs: the backend, the relay, the machine
# started on the first request with the person's home over virtiofs, and
# the copy and write-back for the app machine. The app then picks a folder and changes
# it as a project is changed: a file edited, one added in a new folder,
# one removed, each of which must happen to the host's folder. That app's
# machine is portal-app.nix.
#
# The machines run under TCG: the test VM's KVM modules are kept out, as
# in machines.nix.
{ lib, ... }:

{
  name = "losos-desktop-portal-machine";
  # Two machines boot under emulation, a quarter of an hour each.
  globalTimeout = 2 * 3600;

  node.pkgsReadOnly = false;

  nodes.host =
    { pkgs, ... }:
    let
      # GTK's file chooser, as far as a request can tell, picking for the
      # person: report.txt to open, saved.txt to save.
      standIn = pkgs.writers.writePython3 "losos-portal-stand-in" {
        libraries = [
          pkgs.python3Packages.dbus-python
          pkgs.python3Packages.pygobject3
        ];
        flakeIgnore = [ "E501" ];
      } (builtins.readFile ./portal-stand-in.py);
    in
    {
      imports = [
        ./emulated-guests.nix
        ../modules/libvirt.nix
        ../modules/service-machines.nix
        ../modules/busybox-guests.nix
        ../modules/portal-backend.nix
        ../modules/portal-machine.nix
      ];
      nixpkgs.overlays = [
        (
          final: prev:
          removeAttrs (import ../pkgs final prev) [
            "gtk3"
            "gtk4"
            "qt5"
            "qt6"
          ]
        )
        (final: _: {
          derisk =
            final.runCommand "derisk" { }
              "mkdir -p $out/share/dbus-1/services $out/share/xdg-desktop-portal/portals $out/lib/systemd/user $out/bin";
        })
      ];

      losos.machines.portal = {
        idle = 60;
        # Booted under emulation inside a VM.
        boot = 1800;
      };
      losos.serviceMachines.sys-portal.module = {
        # What went wrong in there, for diagnose() to show.
        services.journald.settings.Journal.ForwardToConsole = true;
        systemd.user.services.losos-portal-stand-in = {
          wantedBy = [ "default.target" ];
          before = [ "losos-portal-serve.service" ];
          serviceConfig = {
            Type = "dbus";
            BusName = "org.freedesktop.impl.portal.desktop.gtk";
            ExecStart = standIn;
            # Python can take minutes to start here. Given up on, it would
            # leave GTK's own unit, of the same bus name, refused.
            TimeoutStartSec = "infinity";
          };
        };
      };

      # An app's machine, which asks for a screenshot, a file and a folder.
      losos.serviceMachines.app = {
        title = "An app's machine";
        cid = 4190;
        memory = 512;
        module = ./portal-app.nix;
      };

      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
      };
      services.getty.autologinUser = "alice";

      virtualisation = {
        cores = 4;
        memorySize = 3072;
        diskSize = 4096;
      };
    };

  testScript =
    builtins.readFile ./qemu-user.py
    + builtins.readFile ./unit-machine.py
    + ''

      portal = "losos-service-machine-sys-portal.service"

      def diagnose():
          print(host.execute("tail -n 150 /var/log/libvirt/qemu/app-console.log")[1])
          print(host.execute("journalctl -b --no-pager -n 40 -u 'losos-portal-home@*' -u 'losos-portal-media@*'")[1])
          print(host.execute("journalctl -b --no-pager -n 120 -u losos-portal-relay -u losos-service-machine-sys-portal -u libvirtd")[1])

      import contextlib

      @contextlib.contextmanager
      def step(name):
          with subtest(name):
              try:
                  yield
              except Exception:
                  diagnose()
                  raise

      host.wait_for_unit("losos-portal-relay.service")
      host.wait_until_succeeds("loginctl show-seat seat0 -p ActiveSession --value | grep -q .")
      host.succeed("su alice -c 'mkdir -p ~/Documents && echo hello from the host > ~/Documents/report.txt'")
      host.succeed("su alice -c 'mkdir -p ~/Documents/project && echo project notes > ~/Documents/project/notes.txt && echo stale > ~/Documents/project/old.txt'")
      as_alice = "su alice -c 'XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "

      with step("nothing runs it until something asks"):
          host.fail(f"systemctl is-active {portal}")

      losos = "org.freedesktop.impl.portal.desktop.losos"
      opens = "/org/freedesktop/portal/desktop org.freedesktop.impl.portal.FileChooser OpenFile osssa{sv}"

      with step("a request withdrawn while the portal machine boots leaves no dialog"):
          host.wait_for_unit("user@1000.service")
          request = f"{losos} /org/test/0"
          host.fail(as_alice + f"busctl --user get-property {request} org.freedesktop.impl.portal.Request version'")
          host.succeed(
              as_alice + f"busctl --user --timeout=2400 call {losos} {opens} "
              + "/org/test/0 org.example.App \"\" Cancelled 0' > /tmp/cancelled 2>&1 &"
          )
          host.wait_until_succeeds(as_alice + f"busctl --user get-property {request} org.freedesktop.impl.portal.Request version'")
          host.succeed(as_alice + f"busctl --user call {request} org.freedesktop.impl.portal.Request Close'")
          host.wait_until_succeeds("grep -qx 'Cancelled closed' /home/alice/.portal-test-titles", timeout=2500)
          host.wait_until_succeeds("grep -q '^ua{sv} 2 ' /tmp/cancelled", timeout=60)

      with step("a host app's request starts the portal machine and is answered there"):
          out = host.succeed(
              as_alice + "busctl --user --timeout=2400 call org.freedesktop.impl.portal.desktop.losos "
              + "/org/freedesktop/portal/desktop org.freedesktop.impl.portal.FileChooser "
              + "OpenFile osssa{sv} /org/test/1 org.example.App \"\" Open 0'",
              timeout=2500,
          )
          assert "file:///home/alice/Documents/report.txt" in out, out
          host.succeed(f"systemctl is-active {portal}")
          runs_by_itself(host, "sys-portal", 4104)
          # The person picked it on the host: the title is the app's own.
          host.succeed("grep -qx Open /home/alice/.portal-test-titles")
          # Their drives' folder is root's; that alice reads it in there is the stand-in's part.
          host.succeed("test \"$(stat -c '%U %a' /run/media/alice)\" = 'root 750'")
          host.fail("su alice -c 'mkdir /run/media/alice/mine'")

      with step("an app in a machine gets a copy, and its save reaches the host"):
          host.succeed("systemctl start losos-service-machine-app.service")
          assert qemu_is_unprivileged(host) == 1
          # Asked for without `interactive`, and the backend is told to ask alice.
          host.wait_until_succeeds("grep -q 'PORTAL-TEST screenshot' /var/log/libvirt/qemu/app-console.log", timeout=1500)
          host.succeed("grep -qx 'app: org.example.App interactive True' /home/alice/.portal-test-titles")
          host.wait_until_succeeds("grep -q 'PORTAL-TEST content: hello from the host' /var/log/libvirt/qemu/app-console.log", timeout=1500)
          host.wait_until_succeeds("grep -q 'saved in the machine' /home/alice/Documents/report.txt", timeout=120)
          # The dialog said which machine asked.
          host.succeed("grep -qx 'app: Open' /home/alice/.portal-test-titles")
          host.wait_until_succeeds("grep -q 'PORTAL-TEST done' /var/log/libvirt/qemu/app-console.log", timeout=120)

      with step("a folder picked for an app in a machine changes on the host as it changes there"):
          host.wait_until_succeeds("grep -q 'PORTAL-TEST folder: project notes' /var/log/libvirt/qemu/app-console.log", timeout=600)
          project = "/home/alice/Documents/project"
          host.wait_until_succeeds(f"grep -q 'edited in the machine' {project}/notes.txt", timeout=120)
          host.wait_until_succeeds(f"grep -q 'made in the machine' {project}/new/file.txt", timeout=120)
          host.wait_until_fails(f"test -e {project}/old.txt", timeout=120)
          # Written as alice, by the relay's helper, not as root.
          host.succeed(f"test $(stat -c %U {project}/new/file.txt) = alice")
          host.wait_until_succeeds("grep -q 'PORTAL-TEST folder done' /var/log/libvirt/qemu/app-console.log", timeout=120)

      with step("the portal machine stops once nothing asks"):
          host.succeed("systemctl stop losos-service-machine-app.service")
          host.wait_until_fails(f"systemctl is-active {portal}", timeout=300)
          has_ended(host, "sys-portal")
    '';
}
