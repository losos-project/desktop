# derisk from its Flatpak or the image's copy (modules/derisk-from-flatpak.nix),
# with a Flatpak that is made here and stand-ins for both copies of derisk,
# which write down who ran.
{ lib, pkgs, ... }:

let
  # What `derisk` is in the copy `name`: `help` works, `session` ends at once
  # if `session` says so, and everything else says which copy it is.
  derisk = name: help: session: ''
    #!/bin/sh
    case $1 in
      help) exit ${toString help} ;;
      session) echo ${name}; exit ${toString session} ;;
      *) echo ${name} ;;
    esac
  '';

  # What the Flatpaks are signed with, both halves of the key.
  keys = pkgs.runCommand "derisk-test-keys" { nativeBuildInputs = [ pkgs.gnupg ]; } ''
    mkdir -m 700 $out
    export GNUPGHOME=$TMPDIR/home
    mkdir -m 700 $GNUPGHOME
    gpg --batch --passphrase "" --quick-gen-key losos@localhost ed25519 sign never
    gpg --export-secret-keys losos@localhost > $out/secret.gpg
    gpg --armor --export losos@localhost > $out/key.asc
  '';
in
{
  name = "losos-desktop-derisk-from-flatpak";
  node.pkgsReadOnly = false;

  nodes.machine =
    { config, pkgs, ... }:
    {
      imports = [
        ../modules/derisk-files.nix
        ../modules/derisk-from-flatpak.nix
      ];
      options.losos.flatpak = {
        url = lib.mkOption { default = "https://site.invalid/flatpak"; };
        key = lib.mkOption { default = "${keys}/key.asc"; };
      };
      config = {
        nixpkgs.overlays = [
          (import ../pkgs)
          (final: _: {
            derisk = final.runCommand "derisk" { } ''
              install -Dm755 ${final.writeText "derisk" (derisk "image" 0 0)} $out/bin/derisk
              mkdir -p $out/share/derisk
              echo 100 > $out/share/derisk/built
            '';
          })
        ];
        virtualisation.cores = 2;
        # Where the login screen belongs, and derisk's units with it.
        systemd.defaultUnit = "graphical.target";
        services.flatpak.enable = true;
        xdg.portal = {
          enable = true;
          extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
          config.common.default = "gtk";
        };
        environment.etc."derisk-run".source = config.losos.desktop.deriskRun;
        # Makes the remote's next org.derisk.Shell: its name, when it was
        # built, its C library, and how its `help` and `session` end.
        environment.etc."make-derisk" = {
          mode = "0755";
          text = ''
            #!/bin/sh
            set -e
            dir=$(mktemp -d)
            mkdir -p $dir/files/system/bin $dir/files/share/derisk $dir/export
            sed "s/NAME/$1/; s/HELP/$4/; s/SESSION/$5/" ${
              pkgs.writeText "derisk" (derisk "NAME" "HELP" "SESSION")
            } > $dir/files/system/bin/derisk
            chmod 755 $dir/files/system/bin/derisk
            echo $2 > $dir/files/share/derisk/built
            echo $3 > $dir/files/system/glibc
            printf '[Application]\nname=org.derisk.Shell\nruntime=org.derisk.None/x86_64/1\n' > $dir/metadata
            flatpak build-export --disable-sandbox --gpg-sign=losos@localhost /repo $dir stable
            flatpak build-update-repo --gpg-sign=losos@localhost /repo
          '';
        };
        environment.systemPackages = [
          pkgs.gnupg
          pkgs.losos-derisk
          pkgs.ostree
        ];
        users.users.alice.isNormalUser = true;
        users.users.bob.isNormalUser = true;
      };
    };

  testScript = ''
    def derisk(arguments, user="alice"):
        """Which copies ran, for a person."""
        return machine.succeed(f"su - {user} -c '/etc/derisk-run {arguments}'").split()

    def install(*words, remote="losos"):
        """Makes a Flatpak and has the system take it, as at its next start."""
        machine.succeed("/etc/make-derisk " + " ".join(map(str, words)))
        machine.succeed(f"flatpak install --system --noninteractive --no-deps --reinstall {remote} org.derisk.Shell")

    def next_start():
        # GnuPG's helpers would hold the shutdown up for 90 seconds.
        machine.succeed("gpgconf --kill all")
        machine.shutdown()
        machine.start()
        machine.wait_for_unit("graphical.target")
        print(machine.succeed("journalctl -b -o cat -u losos-derisk -u losos-derisk-files"))

    machine.wait_for_unit("graphical.target")

    with subtest("without a Flatpak it is the image's copy"):
        assert derisk("derisk") == ["image"]
        assert derisk("--watch derisk session") == ["image"]

    with subtest("a Flatpak is used from the next start on"):
        machine.succeed("ostree init --repo=/repo --mode=archive")
        machine.succeed("gpg --batch --import ${keys}/secret.gpg")
        machine.succeed("flatpak remote-add --system --gpg-import=${keys}/key.asc losos file:///repo")
        install("first", 200, 99, 0, 0)
        assert derisk("derisk") == ["image"]
        next_start()
        assert derisk("derisk") == ["first"]
        assert derisk("--watch derisk session") == ["first"]
        # `derisk` in a terminal is the same.
        assert machine.succeed("su - alice -c 'derisk tree'").split() == ["first"]

    with subtest("root has the image's copy unless it is told otherwise"):
        assert machine.succeed("/etc/derisk-run derisk").split() == ["image"]
        assert machine.succeed("/etc/derisk-run --as-root derisk").split() == ["first"]

    with subtest("nobody can change its files"):
        machine.fail("touch /app/system/bin/derisk")
        options = machine.succeed("findmnt -no OPTIONS /app").split(",")
        assert {"ro", "nosuid", "nodev"} <= set(options), options

    with subtest("an update leaves what runs alone, also once it is cleared away"):
        # Each installation clears away what nobody uses.
        install("between", 250, 99, 0, 0)
        install("second", 300, 99, 0, 0)
        assert derisk("derisk") == ["first"]
        machine.succeed("systemctl kill -s KILL losos-derisk")
        machine.wait_until_succeeds("systemctl show -p SubState --value losos-derisk | grep -x running")
        assert derisk("derisk") == ["first"]
        next_start()
        assert derisk("derisk") == ["second"]
        # `flatpak repair` removes every old version, also one that runs.
        install("newer", 350, 99, 0, 0)
        machine.succeed("flatpak repair --system")
        assert derisk("derisk") == ["image"]

    with subtest("a session that fails at once is the image's, for that person"):
        install("third", 400, 99, 0, 1)
        next_start()
        assert derisk("--watch derisk session") == ["third", "image"]
        assert derisk("--watch derisk session") == ["image"]
        assert derisk("derisk", "bob") == ["third"]

    with subtest("a display manager that fails has the image's copy from then on"):
        machine.succeed("SERVICE_RESULT=success losos-derisk failed")
        assert derisk("derisk", "bob") == ["third"]
        machine.succeed("SERVICE_RESULT=core-dump losos-derisk failed")
        assert derisk("derisk", "bob") == ["image"]
        next_start()
        assert derisk("derisk", "bob") == ["image"]

    with subtest("what cannot work here is not used"):
        for words in [
            ("does-not-run", 500, 99, 1, 0),
            ("old-library", 500, "2.1", 0, 0),
            ("older", 50, 99, 0, 0),
        ]:
            install(*words)
            next_start()
            assert derisk("derisk", "bob") == ["image"], words

    with subtest("nor what came from another remote"):
        install("good", 600, 99, 0, 0)
        next_start()
        assert derisk("derisk", "bob") == ["good"]
        machine.succeed("flatpak remote-add --system --no-gpg-verify other file:///repo")
        install("other", 700, 99, 0, 0, remote="other")
        next_start()
        assert derisk("derisk", "bob") == ["image"]
  '';
}
