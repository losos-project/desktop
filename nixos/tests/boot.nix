# Boot the real image -- UEFI, Limine, the UKI, a disk first boot has to
# lay out -- and check that each systemd piece this OS is built on is doing its
# job, not merely installed.
#
# The pm tree could not do this at all: nothing there had ever booted, and
# docs/boot.md said so. This test is the first thing in the repository that
# can fail because the design is wrong rather than because a build is.
{ self }:

{ lib, ... }:

let
  image = import ./image.nix { inherit self; };
in
{
  name = "losos-desktop-boot";

  # The module adds its own overlay, which the test framework's shared,
  # read-only package set would refuse.
  node.pkgsReadOnly = false;

  nodes.machine = {
    imports = [ image.node ];
    # Test machines have Wi-Fi off, and with it wpa_supplicant, whose unit
    # privileges.nix looks at. The image has it on.
    networking.wireless.enable = lib.mkOverride 5 true;
  };

  testScript =
    { nodes, ... }:
    lib.concatStringsSep "\n" [
      (image.disk nodes.machine)
      ''
        machine.wait_for_unit("multi-user.target")
      ''
      (import ./boot/disk.nix)
      ''
        with subtest("the systemd services the design rests on are running"):
            for unit in [
                "systemd-homed.service",
                "systemd-userdbd.socket",
                "NetworkManager.service",
                "systemd-resolved.service",
                "systemd-oomd.service",
                "systemd-factory-reset.socket",
                "systemd-sysupdate.timer",
                "display-manager.service",
            ]:
                machine.wait_for_unit(unit)
            machine.fail("systemctl is-active systemd-networkd.service")

        with subtest("the image chose drivers from facter's report and kept NVIDIA's unloaded"):
            # QEMU's display is not an NVIDIA card, so no rule matches and the
            # NVIDIA modules the image carries stay out (tests/hardware.nix
            # covers a matching report).
            machine.succeed("systemctl is-active losos-hardware.service losos-hardware-fallback.service")
            machine.succeed("grep -q graphics_card /run/losos/hardware/facter.json")
            machine.succeed("grep -q '\"matched\": \\[\\]' /run/losos/hardware/plan.json")
            machine.succeed("modinfo -n nvidia")
            machine.fail("test -d /sys/module/nvidia")

        with subtest("the kernel takes only signed modules and hardens BPF"):
            # kernel-hardening.nix: module.sig_enforce=1 rides in on the command
            # line the UKI carries. Lockdown is off by default, so root can
            # undervolt the CPU on battery (power.nix).
            machine.succeed("grep -q '\\[none\\]' /sys/kernel/security/lockdown")
            machine.succeed("grep -qx Y /sys/module/module/parameters/sig_enforce")
            # NVIDIA's open module is signed (nvidia.nix), or it could never
            # load. kmodigest's signatures name no signer, only their type;
            # tests/hardware.nix loads it.
            machine.succeed("modinfo -F sig_id nvidia | grep -qx 'PKCS#7'")
            machine.succeed("test \"$(sysctl -n kernel.unprivileged_bpf_disabled)\" = 1")
            machine.succeed("test \"$(sysctl -n net.core.bpf_jit_harden)\" = 2")
            # QEMU emulates no IOMMU here, so only the asking can be checked.
            machine.succeed("grep -qw intel_iommu=on /proc/cmdline")
            machine.succeed("grep -qw iommu.strict=1 /proc/cmdline")

        with subtest("a user is a homed LUKS volume"):
            # homed's first-boot wizard runs only while no regular user exists,
            # so nothing the image ships -- derisk-greeter included -- may count
            # as one. accounts.nix silences a NixOS warning on that reading.
            # userdbctl also prints "begin/end systemd-homed users" marker rows
            # for the UID ranges a filter covers, and homed's range is regular,
            # so without --boundaries=no the output is never empty.
            machine.fail(
                "userdbctl user --disposition=regular --no-legend --boundaries=no | grep -q ."
            )
            # homectl waits two minutes, and a busy runner can take longer;
            # homed goes on making the home then.
            machine.execute(
                "NEWPASSWORD=correct-horse homectl create alice --storage=luks "
                "--disk-size=256M --member-of=wheel --enforce-password-policy=no"
            )
            machine.wait_until_succeeds("homectl inspect alice | grep -q 'State: inactive'")
            machine.succeed("userdbctl user alice | grep -q 'Storage: luks'")
            # glibc's NSS reaches nss-systemd through the configured nscd
            # forwarder, so homed users must be visible to ordinary lookups.
            machine.succeed("getent passwd alice")

        with subtest("the first login after setup goes straight to the desktop"):
            # What `derisk setup` leaves when its last page is done (derisk's
            # first_login.rs): the new user and password, root's alone, which
            # the display manager logs in with once instead of showing the
            # login screen. A restart starts the round that takes it.
            machine.succeed("umask 077; printf 'alice\\0correct-horse' > /run/derisk-first-login")
            machine.succeed("systemctl restart display-manager.service")
            machine.wait_until_succeeds(
                "loginctl list-sessions --no-legend | grep -q alice", timeout=300
            )
            machine.wait_until_succeeds("pgrep -u alice -f 'derisk session'", timeout=120)
            # Taken once: the next round shows the login screen.
            machine.succeed("test ! -e /run/derisk-first-login")

        with subtest("the privacy display's face counter runs"):
            # The VM has no camera: the counter says so and exits, which is
            # how the session learns there is nothing to watch with.
            machine.succeed("derisk-faces watch | grep -qx 'camera none'")

        with subtest("sysupdate sees the installed version"):
            # The test VM has no route to the release feed, and without
            # --offline sysupdate fails on the download before listing what is
            # installed.
            machine.succeed(
                "${nodes.machine.systemd.package}/lib/systemd/systemd-sysupdate --offline list | grep -q '1'"
            )

        with subtest("the system knows when it was last the newest one"):
            # No site answers here, which its status says in time.
            machine.wait_until_succeeds(
                "systemctl show -P StatusText losos-update-confirmed | grep -E '^(Known|Not confirmed)'"
            )

        with subtest("losos-machine makes the machines and pm is gone"):
            machine.succeed("command -v losos-machine")
            machine.fail("command -v pm")
      ''
      (import ./privileges.nix)
      ''
        with subtest("the terminal is derisk-terminal, with a Nerd Font, and foot is gone"):
            machine.succeed("command -v derisk-terminal")
            machine.succeed("test -e /run/current-system/sw/share/applications/org.derisk.terminal.desktop")
            machine.fail("command -v foot")
            machine.succeed("fc-list : family | grep -q 'Hack Nerd Font'")
            machine.succeed("fc-list : family | grep -q 'Symbols Nerd Font'")

        # Every command above ran through the system profile, so they already
        # ran uutils; this names which tool answers.
        with subtest("the shell's tools are uutils and Sequoia's gpg"):
            machine.succeed("ls --version | grep -q uutils")
            # uutils' find names only its number, so by the package it is from.
            machine.succeed("realpath \"$(command -v find)\" | grep -q uutils-findutils")
            # Its name has a no-break space on either side.
            machine.succeed("gpg --version | grep -q Chameleon")
            machine.succeed("command -v sq")
            # A key, a signature and its check, through GnuPG's agent, as git
            # signs and verifies a commit; loopback because the test has no one
            # to answer pinentry. The check runs after the signing, not piped
            # from it: the chameleon's --verify answers BAD to a signature
            # still being made by a second gpg, though the same bytes check
            # out from a file.
            machine.succeed(
                "install -d -m 700 /tmp/gnupg && export GNUPGHOME=/tmp/gnupg"
                " && gpg --batch --pinentry-mode loopback --passphrase test"
                " --quick-gen-key 'Test <test@example.org>' ed25519 sign never"
                " && echo hello > /tmp/msg"
                " && gpg --batch --pinentry-mode loopback --passphrase test"
                " --armor --detach-sign -o /tmp/msg.asc /tmp/msg"
                " && gpg --verify /tmp/msg.asc - < /tmp/msg"
            )

        with subtest("the security report answers on the system bus"):
            machine.succeed(
                "busctl call io.losos.Security1 /io/losos/Security1 "
                "org.freedesktop.DBus.Introspectable Introspect"
            )
            # The service itself may not read this one (services.nix).
            import json
            report = json.loads(machine.succeed(
                "busctl --json=short call io.losos.Security1 /io/losos/Security1 "
                "io.losos.Security1 GetHostSecurityAttrs"
            ))["data"][0]
            jit = [a for a in report if a["AppstreamId"]["data"].endswith("BpfJitHarden")][0]
            assert jit["Flags"]["data"] & 1, jit
      ''
      (import ./boot/glibc.nix { inherit nodes; })
      (import ./boot/firmware.nix { inherit nodes; })
    ];
}
