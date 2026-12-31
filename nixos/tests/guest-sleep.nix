# Sleep for the systems that app support runs (guest-sleep.nix,
# docs/guest-sleep.md): one that nobody uses is frozen after five minutes and
# its memory goes to swap, past zswap. One that is used stays awake, waking
# goes on where it was, signing out shuts a sleeping one down properly, and
# on a disk that turns it is stopped instead.
#
# Podman, systemd and the kernel's control groups are the image's own. The
# systems are stand-ins: programs that hold memory and count.
{ ... }:

{
  name = "losos-desktop-guest-sleep";
  node.pkgsReadOnly = false;

  nodes.machine =
    { lib, pkgs, ... }:
    let
      # Holds 300 MB in shared memory, as a QEMU's is, that does not compress.
      hold = folder: ''
        head -c 300000000 /dev/urandom > ${folder}/memory
        while :; do echo tick >> ${folder}/ticks; sleep 1; done
      '';
      system = pkgs.writeShellScript "system" ''
        mkdir -p "$XDG_RUNTIME_DIR/$1"
        trap 'echo "$1 ended" >> "$HOME/shut-down"; exit 0' TERM
        ${hold "$XDG_RUNTIME_DIR/$1"}
      '';
    in
    {
      imports = [
        ../modules/guest-sleep.nix
        ../modules/linux-systems.nix
        ../modules/windows-apps.nix
      ];
      nixpkgs.overlays = [
        (import ../pkgs)
        (final: prev: {
          # Nothing here opens an app or sets Windows up.
          windows-app-support = prev.windows-app-support.override {
            app-windows = final.writeShellScriptBin "app-windows" "";
            windows-app-server = final.runCommand "stand-in" { } ''
              mkdir -p $out/bin
              touch $out/bin/server.exe $out/bin/runtime.dll
            '';
            windows-card-guest = final.runCommand "stand-in" { } "mkdir $out";
          };
        })
      ];

      systemd.user.services."linux-system@".serviceConfig = {
        ExecStart = lib.mkForce "${system} %i";
        ExecStop = lib.mkForce [
          "-${lib.getExe pkgs.losos-guest-sleep} wake %i"
          "${pkgs.runtimeShell} -c 'echo %i stops >> $HOME/shut-down'"
        ];
      };
      environment.etc."guest.tar.gz".source = pkgs.dockerTools.buildImage {
        name = "registry.test/guest";
        tag = "stand-in";
        copyToRoot = [ pkgs.busybox ];
        config.Cmd = [
          "/bin/sh"
          "-c"
          (hold "/dev/shm")
        ];
      };

      # As the image has it (hardware.nix, swap.nix).
      boot.zswap.enable = true;
      virtualisation.emptyDiskImages = [ 2048 ];
      # A test's machine has none, which goes before mkForce.
      swapDevices = lib.mkOverride 5 [
        {
          device = "/dev/vdb";
          randomEncryption.enable = true;
        }
      ];

      # People as the image has them (windows-apps.nix, the test).
      services.homed.enable = true;
      systemd.sysusers.enable = true;
      users.mutableUsers = false;
      virtualisation.memorySize = 3072;
      # Two of the stand-ins keep their memory there.
      services.logind.settings.Login.RuntimeDirectorySize = "1G";
    };

  testScript = ''
    import json
    import shlex

    RUN = "su -l alice -c 'XDG_RUNTIME_DIR=/run/user/60001 {}'"
    RUNTIME = "/run/user/60001"

    def alice(command):
        return machine.succeed(RUN.format(command))

    def state(system):
        return json.loads(alice(f"{system}-app-support status"))["state"]

    def ticks(system):
        if system == "windows":
            return int(alice("podman exec Windows wc -l /dev/shm/ticks").split()[0])
        return int(machine.succeed(f"wc -l < {RUNTIME}/{system}/ticks"))

    def group(system):
        if system == "windows":
            path = alice("podman inspect --format {{.State.CgroupPath}} Windows")
        else:
            path = alice(f"systemctl --user show -P ControlGroup linux-system@{system}")
        # systemd names slices with backslashes, which a shell would take away.
        return shlex.quote("/sys/fs/cgroup" + path.strip())

    def freezer(system):
        return group(system) + ("/" if system == "windows" else "/guest/") + "cgroup.freeze"

    def megabytes(system):
        shared = machine.succeed(f"grep ^shmem\\  {group(system)}/memory.stat").split()[1]
        return int(shared) // 1000000

    # Told to stop, and then over by itself, which a frozen one cannot be.
    def ends(*systems):
        return [f"{system} {what}" for system in systems for what in ["stops", "ended"]]

    def turns(yes):
        for disk in machine.succeed("ls /sys/block").split():
            machine.succeed(f"echo {yes} > /sys/block/{disk}/queue/rotational || true")

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("swap.target")
    machine.succeed("grep -q /dev/ /proc/swaps")
    turns(0)
    machine.succeed(
        "NEWPASSWORD=correct-horse homectl create alice --uid=60001 --storage=directory"
        " --enforce-password-policy=no"
    )
    machine.succeed("PASSWORD=correct-horse homectl activate alice")
    machine.succeed("loginctl enable-linger alice")
    machine.wait_for_unit("user@60001.service")
    alice("systemctl --user is-active losos-guest-sleep")
    alice("podman load --input /etc/guest.tar.gz")
    alice("mkdir -p .local/share/{windows,ubuntu,fedora}-app-support")
    for system in ("ubuntu", "fedora"):
        alice(f"touch .local/share/{system}-app-support/ready .local/share/{system}-app-support/disk.qcow2")
        alice(f"systemctl --user start linux-system@{system}")
    alice("podman run --detach --name Windows --network none --shm-size 400m registry.test/guest:stand-in")
    # An app of Fedora's is open.
    alice("systemd-run --user --unit=app losos-guest-sleep using fedora sleep infinity")
    for system in ("windows", "ubuntu", "fedora"):
        machine.wait_until_succeeds(f"[ $(grep ^shmem\\  {group(system)}/memory.stat | cut -d ' ' -f 2) -gt 290000000 ]")
    machine.sleep(240)
    assert state("ubuntu") == "starting", state("ubuntu")

    with subtest("systems that nobody uses sleep, and their memory is in swap"):
        for system in ("windows", "ubuntu"):
            machine.wait_until_succeeds(f"grep -x 1 {freezer(system)}", timeout=240)
            machine.wait_until_succeeds(f"[ $(grep ^shmem\\  {group(system)}/memory.stat | cut -d ' ' -f 2) -lt 70000000 ]", timeout=240)
            swapped = int(machine.succeed(f"cat {group(system)}/memory.swap.current"))
            zipped = int(machine.succeed(f"cat {group(system)}/memory.zswap.current"))
            assert swapped > 230000000 and zipped < 1000000, (swapped, zipped)
            assert state(system) == "off", state(system)

    with subtest("one with an app open stays awake"):
        before = ticks("fedora")
        assert megabytes("fedora") > 290
        machine.sleep(5)
        assert ticks("fedora") > before
        assert state("fedora") == "starting", state("fedora")

    with subtest("waking goes on where it was"):
        alice("losos-guest-sleep wake windows")
        before = ticks("windows")
        machine.sleep(5)
        assert ticks("windows") > before
        machine.succeed(f"grep -x max {group('windows')}/memory.zswap.max")
        assert state("ubuntu") == "off"

    with subtest("one that sleeps shuts down properly when it is told to stop"):
        alice("timeout 60 systemctl --user stop linux-system@ubuntu")
        assert machine.succeed("cat /home/alice/shut-down").splitlines() == ends("ubuntu")

    with subtest("with swap on a disk that turns, it stops instead"):
        turns(1)
        alice("systemctl --user stop app")
        machine.wait_until_succeeds("grep 'fedora ended' /home/alice/shut-down", timeout=480)
        assert state("fedora") == "off", state("fedora")
        # So does Windows, which nobody used after it woke.
        machine.wait_until_succeeds(RUN.format("podman inspect --format {{.State.Status}} Windows | grep exited"), timeout=240)

    with subtest("signing out wakes one that sleeps, for it to shut down"):
        turns(0)
        alice("systemctl --user start linux-system@ubuntu")
        machine.wait_until_succeeds(f"grep -x 1 {freezer('ubuntu')}", timeout=480)
        machine.succeed("loginctl disable-linger alice")
        machine.wait_until_succeeds("systemctl show -P ActiveState user@60001 | grep -E '^(inactive|failed)'", timeout=60)
        shut_down = machine.succeed("cat /home/alice/shut-down || cat /home/alice.homedir/shut-down").splitlines()
        assert shut_down == ends("ubuntu", "fedora", "ubuntu"), shut_down
  '';
}
