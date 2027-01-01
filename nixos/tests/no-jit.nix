# Which services may make machine code while they run (modules/no-jit.nix):
# none, but for the ones that start a person's programs, and QEMU where it has
# to emulate. Python asks for memory to write and run.
{ ... }:

{
  name = "losos-desktop-no-jit";

  nodes.machine =
    { lib, pkgs, ... }:
    let
      asks = pkgs.writers.writePython3 "asks" { } ''
        import mmap
        mmap.mmap(-1, 4096, prot=mmap.PROT_WRITE | mmap.PROT_EXEC)
      '';
      service.serviceConfig = {
        Type = "oneshot";
        ExecStart = asks;
      };
    in
    {
      imports = [ ../modules/no-jit.nix ];
      # The shell of this test, for what it starts.
      losos.jit.services = [ "backdoor" ];
      systemd.services = lib.genAttrs [
        "asks"
        "losos-machine@"
        "losos-service-machine-asks"
      ] (_: service);
      systemd.user.services = lib.genAttrs [
        "asks"
        "app-asks"
      ] (_: service);
      users.users.alice = {
        isNormalUser = true;
        uid = 1000;
        linger = true;
      };
    };

  testScript = ''
    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("user@1000.service")
    alice = "systemctl --user --machine=alice@"

    with subtest("a service may not, and one that starts a person's programs may"):
        machine.fail("systemctl start asks")
        assert "PermissionError" in machine.succeed("journalctl -b -u asks")
        machine.fail(f"{alice} start asks")
        machine.succeed(f"{alice} start app-asks", "systemd-run --wait $(systemctl cat asks | grep -oP '^ExecStart=\\K.*')")
        said = machine.succeed(
            "systemctl show --value -p MemoryDenyWriteExecute systemd-logind user@1000 getty@tty1"
        )
        assert said.split() == ["yes", "no", "no"], said

    with subtest("QEMU may where there is no KVM"):
        kvm = machine.execute("grep -qwE 'vmx|svm' /proc/cpuinfo")[0] == 0
        for name in ("losos-machine@one", "losos-service-machine-asks"):
            may = machine.execute(f"systemctl start {name}")[0] == 0
            assert may != kvm, (name, kvm)

    with subtest("nothing of the system's fails for it"):
        machine.succeed("systemctl reset-failed asks", "systemctl reset-failed 'losos-*'")
        assert machine.succeed("systemctl list-units --failed --plain --no-legend").strip() == ""
  '';
}
