# `flatpak` in the host's terminal (src/losos-flatpak, docs/hypervisor.md,
# "In a terminal"): the Flatpak machine's own, run there. An administrator
# types it with the machine off, and it starts the machine and answers. An
# app installed with it from files on the host is in the machine, where the
# Store looks, and runs. What a person or a script relies on goes across:
# the terminal and its size, Ctrl-C, pipes, errors and the exit status.
#
# The machine is made by the host from the template the image ships and has
# nothing in it for this: the command brings its half along. It runs under
# TCG, with the test VM's KVM modules kept out, so it does not depend on
# nested virtualisation the runner may not give.
{ lib, ... }:

{
  name = "losos-desktop-flatpak-command";

  node.pkgsReadOnly = false;

  nodes.machine =
    { pkgs, ... }:
    let
      arch = pkgs.stdenv.hostPlatform.linuxArch;
      # An app and the runtime it needs, each in one file: busybox, linked
      # statically, and a script that says hello.
      app = pkgs.runCommand "hello-flatpak" { nativeBuildInputs = [ pkgs.flatpak ]; } ''
        export HOME=$TMPDIR
        mkdir -p runtime/usr/bin runtime/files app/files/bin app/export $out
        cp ${pkgs.pkgsStatic.busybox}/bin/busybox runtime/usr/bin/sh
        ln -s sh runtime/usr/bin/sleep
        ln -s sh runtime/usr/bin/stty
        printf '[Runtime]\nname=org.losos.Runtime\n' > runtime/metadata
        printf '#!/bin/sh\necho "hello from $FLATPAK_ID"; exit 5\n' > app/files/bin/hello
        chmod +x app/files/bin/hello
        printf '%s\n' '[Application]' name=org.losos.Hello \
          runtime=org.losos.Runtime/${arch}/stable command=hello > app/metadata
        flatpak build-export --runtime repo runtime stable
        flatpak build-export repo app stable
        flatpak build-bundle --runtime repo $out/runtime.flatpak org.losos.Runtime stable
        flatpak build-bundle repo $out/hello.flatpak org.losos.Hello stable
      '';
    in
    {
      imports = [
        ../modules/libvirt.nix
        ../modules/machines.nix
        ../modules/flatpak-machine.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      # The one template this needs.
      losos.machines.guests = lib.mkForce { losos-flatpak = ../guest/flatpak.nix; };

      boot.blacklistedKernelModules = [
        "kvm_intel"
        "kvm_amd"
      ];
      virtualisation = {
        cores = 4;
        memorySize = 4096;
        diskSize = 12 * 1024;
      };

      security.polkit.enable = true;
      users.users.alex = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
      };
      environment.etc."hello".source = app;
      environment.systemPackages = [ pkgs.util-linux ];
    };

  testScript = ''
    import shlex

    virsh = "virsh -c qemu:///system"

    def alex(command):
        return f"su - alex -c {shlex.quote(command)}"

    def terminal(command):
        """The same, typed in a terminal of 33 rows and 101 columns."""
        typed = f"stty rows 33 cols 101; {command}"
        return alex(f"script -qec {shlex.quote(typed)} /dev/null")

    machine.wait_for_unit("losos-system-machines.service")
    assert machine.succeed(f"{virsh} domstate flatpak").strip() == "shut off"

    with subtest("it starts the machine and answers"):
        out = machine.succeed(alex("flatpak --version 2>/tmp/errors"), timeout=1500)
        assert out.startswith("Flatpak "), out
        assert "Starting the Flatpak machine" in machine.succeed("cat /tmp/errors")
        machine.succeed(f"{virsh} domstate flatpak | grep -qx running")

    with subtest("it is the machine's Flatpak, with its remote"):
        machine.wait_until_succeeds(alex("flatpak remotes --columns=name | grep -qx flathub"), timeout=300)
        # Nothing of Flatpak is on the host.
        machine.fail("test -e /var/lib/flatpak")

    with subtest("it installs from files on the host, where the Store looks"):
        machine.succeed(alex("flatpak install -y --noninteractive /etc/hello/runtime.flatpak >&2"), timeout=600)
        machine.succeed(alex("cd /etc/hello && flatpak install -y --noninteractive hello.flatpak >&2"), timeout=600)
        assert machine.succeed(alex("flatpak list --app --columns=application")).split() == ["org.losos.Hello"]
        assert "org.losos.Hello" in machine.succeed(alex("flatpak list --system --app"))

    with subtest("what an app prints and how it exits come back"):
        status, out = machine.execute(alex("flatpak run org.losos.Hello"), timeout=300)
        assert (status, out) == (5, "hello from org.losos.Hello\n"), (status, out)

    with subtest("pipes, errors and a script's own input"):
        out = machine.succeed(alex("echo typed | flatpak run --command=sh org.losos.Hello -c 'read x; echo got $x'"))
        assert out == "got typed\n", out
        machine.succeed(alex("flatpak install nothing.such 2>/tmp/errors >/dev/null; test $? = 1"))
        assert "error:" in machine.succeed("cat /tmp/errors")
        out = machine.succeed(alex("printf 'a\\nb\\n' | while read x; do flatpak --version >/dev/null; echo $x; done"))
        assert out == "a\nb\n", out

    with subtest("the terminal, its size and Ctrl-C"):
        out = machine.succeed(terminal("flatpak run --command=sh org.losos.Hello -c 'test -t 0 && test -t 1 && stty size'"))
        assert "33 101" in out, out
        # Typed a while after the app has started to wait.
        status, out = machine.execute(
            "(sleep 30; printf '\\003') | "
            + terminal("flatpak run --command=sh org.losos.Hello -c 'echo waiting; sleep 600; echo missed'"),
            timeout=300,
        )
        assert "waiting" in out and "missed" not in out, out

    with subtest("interrupted here, it stops there"):
        machine.succeed(
            "systemd-run --unit=long --uid=alex -- "
            "flatpak run --command=sh org.losos.Hello -c 'exec sleep 601'"
        )
        machine.sleep(20)
        machine.succeed("systemctl is-active long.service", "systemctl stop long.service")
        machine.wait_until_succeeds(alex("flatpak ps --columns=application | wc -l | grep -qx 0"), timeout=120)
  '';
}
