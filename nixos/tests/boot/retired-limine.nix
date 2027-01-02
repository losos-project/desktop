# The end of secure-boot.nix: LosOS's own Limine from before generation 2,
# signed and all, no longer starts on a PC that has started this one with
# Secure Boot on (docs/secure-boot.md, "Old boot loaders are refused").
#
# This build's Limine with the older number in its .sbat section stands in for
# it, because that number is all shim goes by.
{
  nodes,
  key,
  pkgs,
}:

let
  inherit (nodes.machine.system.build) limine secureBoot;
  retired =
    pkgs.runCommand "limine-generation-1.efi" { nativeBuildInputs = [ pkgs.buildPackages.sbsigntool ]; }
      ''
        sed 's/limine\.losos,[0-9],/limine.losos,1,/' ${limine.efi}/limine.efi > unsigned.efi
        grep -aq 'limine.losos,1,' unsigned.efi
        sbsign --key ${key}/key.pem --cert ${key}/cert.pem --output $out unsigned.efi
      '';
in
''
  with subtest("shim's list in the firmware has this Limine's generation"):
      # The first start's Limine wrote it, and shim gives the OS a copy.
      level = machine.succeed(
          "tail -c +5 /sys/firmware/efi/efivars/SbatLevelRT-605dab50-e046-4300-abb6-3dd810dd8b23"
      ).splitlines()
      assert "limine.losos,2" in level, level
      assert any(line.startswith("shim,") for line in level), level

  with subtest("shim refuses the Limine from before it"):
      for directory in ["BOOT", "losos"]:
          machine.succeed(f"cp ${retired} {esp}/EFI/{directory}/${secureBoot.secondStage}")
      machine.succeed("sync")
      started = len(machine.get_console_log())
      machine.crash()
      machine.start()
      # Enter leaves shim's message, and the restart after it ends the line
      # that the driver waits for.
      for _ in range(60):
          if "Security Violation" in machine.get_console_log()[started:]:
              break
          machine.send_key("ret")
          time.sleep(2)
      refused = machine.get_console_log()[started:]
      assert "Security Violation" in refused
      assert "Linux version" not in refused
''
