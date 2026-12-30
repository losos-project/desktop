# Backups to a LosOS box (backup.nix, docs/backup.md).
#
# `box` is a LosOS box as far as the backups can tell: Nextcloud at
# its root and Forgejo at /git/, where LosOS Repos has Forgejo's shapes for
# what the backups use, behind one nginx with a self-signed
# certificate for testbox.local, made the way the box makes its own
# (modules/tls.nix in the LosOS repository), and the certificate with its
# fingerprint under /setup/. `desktop` is a person's session with the
# backups module, which signs in to both (to LosOS cloud with a password,
# to LosOS Repos with a token made on the box), backs up a home with files and a
# repository, and backs up again after changing them. Then it reaches the
# box as a PC with a LosOS boxes machine does, through the address the
# relay's hosts file names, and skips the run once no machine names it.
#
# Only what the backups need, not the whole image, so it runs without KVM.
{ lib, ... }:

let
  boxName = "testbox.local";
  cloudPassword = "Cloud-test-password-1";
  gitPassword = "Git-test-password-1";
in
{
  name = "losos-desktop-backup";

  # The desktop's packages come from the OS's overlay; the box's are
  # nixpkgs' own.
  node.pkgsReadOnly = false;

  nodes.box = import ./backup/box.nix { inherit boxName; };

  nodes.desktop =
    { nodes, pkgs, ... }:
    {
      imports = [ ../modules/backup.nix ];
      environment.systemPackages = [
        pkgs.curl
        pkgs.git
        pkgs.openssl
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      networking.hosts.${nodes.box.networking.primaryIPAddress} = [ boxName ];
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
      };
    };

  testScript =
    { nodes, ... }:
    let
      boxAddress = nodes.box.networking.primaryIPAddress;
      forgejo = "${nodes.box.services.forgejo.package}/bin/forgejo";
    in
    lib.concatStringsSep "\n" [
      ''
        import json
        import shlex

        def alice(command):
            return desktop.succeed(f"su - alice -c {shlex.quote(command)}")

        def last():
            return json.loads(alice("cat ~/.local/state/losos-backup/last.json"))["last"]

        def back_up():
            # The unit Settings' "Back up now" starts, in alice's own manager.
            desktop.succeed("systemctl --user -M alice@ start losos-backup-now.service")
            report = last()
            assert report["outcome"] == "done", report
            return report

        def forgejo(path):
            return json.loads(box.succeed(
                f"curl -sf -u alice:${gitPassword} http://127.0.0.1:3000/api/v1/repos/alice/{path}"
            ))

        files = "/var/lib/nextcloud/data/alice/files/Backups/desktop"

        start_all()
        box.wait_for_unit("phpfpm-nextcloud.service")
        box.wait_for_unit("forgejo.service")
        box.wait_for_unit("nginx.service")
        box.wait_for_open_port(3000)
        box.succeed(
            "OC_PASS=${cloudPassword} nextcloud-occ user:add --password-from-env alice",
            "su -s /bin/sh forgejo -c '${forgejo} --work-path /var/lib/forgejo"
            " --config /var/lib/forgejo/custom/conf/app.ini admin user create"
            " --username alice --password ${gitPassword} --email alice@example.com --must-change-password=false'",
        )
        desktop.wait_for_unit("multi-user.target")
        desktop.succeed("loginctl enable-linger alice")
        desktop.wait_for_unit("user@1000.service")
      ''
      (import ./backup/home.nix)
      (import ./backup/sign-in.nix { inherit boxName cloudPassword forgejo; })
      (import ./backup/runs.nix { inherit gitPassword; })
      ''
        with subtest("through a LosOS boxes machine, and skipped without one"):
            # The relay's file for a machine named boxes; this desktop has no
            # machines, so the address is the box's own.
            desktop.succeed(
                "mkdir -p /run/losos-boxes/hosts",
                "echo '${boxAddress} ${boxName}' > /run/losos-boxes/hosts/boxes",
            )
            status = json.loads(alice("losos-backup status"))
            assert status["routed"] and status["boxes"] == ["${boxName}"], status
            report = back_up()
            assert report["machine"] == "boxes" and report["unchanged"] == 1, report
            assert not report["configs_changed"], report
            desktop.succeed("rm /run/losos-boxes/hosts/boxes")
            desktop.succeed("systemctl --user -M alice@ start losos-backup-now.service")
            report = last()
            assert report["outcome"] == "skipped", report

        with subtest("the timer's run waits for a day to pass, or as long as set"):
            desktop.succeed("echo '${boxAddress} ${boxName}' > /run/losos-boxes/hosts/boxes")
            desktop.succeed("systemctl --user -M alice@ start losos-backup.service")
            assert last() == report, last()
            desktop.fail("su - alice -c 'losos-backup every 0'")
            alice("losos-backup every 1")
            assert json.loads(alice("losos-backup status"))["every_hours"] == 1
            # The last backup, made two hours old.
            history = json.loads(alice("cat ~/.local/state/losos-backup/last.json"))
            history["last_done"] -= 7200
            alice(f"printf %s {shlex.quote(json.dumps(history))} > ~/.local/state/losos-backup/last.json")
            desktop.succeed("systemctl --user -M alice@ start losos-backup.service")
            # Not by its time: in whole seconds, it can be the skipped run's too.
            assert last()["outcome"] == "done", last()
      ''
    ];
}
