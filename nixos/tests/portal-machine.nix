# The portal machine (portal-machine.nix, docs/portal-machine.md), from
# request to file. The host's person asks for a file through the host's
# backend; then an app in another machine asks, gets a copy of the file
# picked for it, and saves it, which must change the file on the host; and
# the portal machine starts afresh once the person has signed out.
#
# Nobody is at the screen to click, so in the portal machine a stand-in
# takes derisk's backend's name before it could be started, and picks a
# fixed file each time, writing the title it was shown into the person's
# home, which the machine shares with the host. It writes down how a
# screenshot was asked for, and gives none. Files as the picker, and a
# question, are tried in portal-picker.nix.
# Everything else is what a PC runs: the machine started before anyone asks and
# handed the person's home, and the copy and write-back for the app machine
# (portal-app.nix). The app then picks a folder, edits a file in it, adds one
# in a new folder and removes one, which must happen to the host's folder.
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
      # The file picker, as far as a request can tell, picking for the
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
        ../modules/hypervisor.nix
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
      ];

      losos.machines.portal.boot = 1800; # Emulated inside a VM.
      systemd.services.losos-portal-early.unitConfig.ConditionPathExists = lib.mkForce [ ];
      losos.serviceMachines.sys-portal.module = {
        # What went wrong in there, for diagnose() to show.
        services.journald.settings.Journal.ForwardToConsole = true;
        systemd.user.services.losos-portal-stand-in = {
          wantedBy = [ "default.target" ];
          before = [ "losos-portal-serve.service" ];
          serviceConfig = {
            Type = "dbus";
            BusName = "org.freedesktop.impl.portal.desktop.derisk";
            ExecStart = standIn;
            # Python can take minutes to start here. Given up on, it would
            # leave derisk's own unit, of the same bus name, refused.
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
    builtins.readFile ./unit-machine.py
    + builtins.readFile ./portal-steps.py
    + ''

      portal = "losos-service-machine-sys-portal.service"

      # What the app's machine says on its console.
      def app_says(what, timeout=1500):
          said = "journalctl -b --no-pager -o cat -u losos-service-machine-app"
          host.wait_until_succeeds(f"{said} | grep 'PORTAL-TEST {what}'", timeout=timeout)

      host.wait_for_unit("losos-portal-relay.service")
      host.wait_until_succeeds("loginctl show-seat seat0 -p ActiveSession --value | grep -q .")
      host.succeed("su alice -c 'mkdir -p ~/Documents && echo hello from the host > ~/Documents/report.txt'")
      host.succeed("su alice -c 'mkdir -p ~/Documents/project && echo project notes > ~/Documents/project/notes.txt && echo stale > ~/Documents/project/old.txt'")
      as_alice = "su alice -c 'XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "

      with step("it runs, with alice's folders, before anything asks"):
          for unit in "losos-portal-home@alice", "losos-portal-media@alice", portal:
              host.wait_until_succeeds(f"systemctl is-active {unit}", timeout=300)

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

      with step("a host app's request is answered in the portal machine"):
          out = host.succeed(
              as_alice + f"busctl --user --timeout=2400 call {losos} {opens} "
              + "/org/test/1 org.example.App \"\" Open 0'",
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

      with step("a question about a folder, as losos-folders asks it, is answered there"):
          out = host.succeed(
              as_alice + f"busctl --user --timeout=600 call {losos} /org/freedesktop/portal/desktop "
              + "org.freedesktop.impl.portal.Access AccessDialog osssssa{sv} /org/test/2 org.example.App \"\" "
              + "\"Open Music?\" org.example.App \"It can read it.\" 1 grant_label s Allow'",
              timeout=700,
          )
          assert out.startswith("ua{sv} 0 "), out
          host.succeed("grep -qx 'org.example.App: Open Music[?] Allow' /home/alice/.portal-test-titles")

      with step("an app in a machine gets a copy, and its save reaches the host"):
          host.succeed("systemctl start losos-service-machine-app.service")
          runs_by_itself(host, "app", 4190)
          # Asked for without `interactive`, and the backend is told to ask alice.
          app_says("screenshot")
          host.succeed("grep -qx 'app: org.example.App interactive True' /home/alice/.portal-test-titles")
          app_says("content: hello from the host")
          host.wait_until_succeeds("grep -q 'saved in the machine' /home/alice/Documents/report.txt", timeout=120)
          # The dialog said which machine asked.
          host.succeed("grep -qx 'app: Open' /home/alice/.portal-test-titles")
          app_says("done", timeout=120)

      with step("a folder picked for an app in a machine changes on the host as it changes there"):
          app_says("folder: project notes", timeout=600)
          project = "/home/alice/Documents/project"
          host.wait_until_succeeds(f"grep -q 'edited in the machine' {project}/notes.txt", timeout=120)
          host.wait_until_succeeds(f"grep -q 'made in the machine' {project}/new/file.txt", timeout=120)
          host.wait_until_fails(f"test -e {project}/old.txt", timeout=120)
          # Written as alice, by the relay's helper, not as root.
          host.succeed(f"test $(stat -c %U {project}/new/file.txt) = alice")
          app_says("folder done", timeout=120)

      with step("the portal machine starts afresh once alice has signed out"):
          host.succeed("systemctl stop losos-service-machine-app.service")
          before = host.succeed(f"systemctl show -P InvocationID {portal}").strip()
          # Or she is signed in again at once.
          host.succeed("systemctl mask --runtime --now getty@tty1.service", "loginctl terminate-user alice")
          gone = "test ! -e /run/losos-portal/person/person"
          host.wait_until_succeeds(f"{gone} && systemctl is-active {portal}", timeout=300)
          host.fail(f"systemctl show -P InvocationID {portal} | grep {before}")
          host.fail("systemctl is-active losos-portal-home@alice")
    '';
}
