# Windows' apps on the PC's graphics card (docs/windows-graphics.md):
# losos-windows-card, which each person has running beside their Windows, and
# what the kernel must let it do. Windows' container gets no card.
{
  config,
  lib,
  pkgs,
  ...
}:

{
  # The card reads Windows' memory where it is, through the kernel's udmabuf.
  # It lies in pages of 2 MiB, of which udmabuf takes a list of 1024 unless
  # told, and a game may keep more than those 2 GiB on the card. It is built
  # into the kernel, which reads no modprobe.d for it.
  boot.kernelParams = [ "udmabuf.list_limit=2048" ];
  system.requiredKernelConfig = [ (config.lib.kernelConfig.isYes "UDMABUF") ];
  # For the person who is signed in at this PC, as for the card. The rule must
  # come before systemd's 73-seat-late.rules, which acts on the tag.
  services.udev.packages = [
    (pkgs.writeTextDir "lib/udev/rules.d/70-losos-windows-card.rules" ''
      KERNEL=="udmabuf", SUBSYSTEM=="misc", TAG+="uaccess"
    '')
  ];
  # Windows' memory is a file, and the kernel gives files small pages unless
  # told. QEMU asks for large ones, with which Windows runs faster.
  systemd.tmpfiles.settings.losos-windows-card."/sys/kernel/mm/transparent_hugepage/shmem_enabled".w.argument =
    "advise";

  systemd.user.services.losos-windows-card = {
    description = "Draw Windows' apps with the graphics card";
    wantedBy = [ "graphical-session.target" ];
    partOf = [ "graphical-session.target" ];
    after = [ "graphical-session.target" ];
    # Made with the first Windows (windows-app-support-card.nix), which also
    # starts this unit.
    unitConfig.ConditionPathExists = "%S/windows-app-support/card";
    # Nothing that takes a user namespace (ProtectSystem= and the like): QEMU
    # runs in one of the person's, and only from outside can this program
    # open its memory. It confines itself with Landlock once it has.
    serviceConfig = {
      ExecStart = "${lib.getExe pkgs.losos-windows-card} %S/windows-app-support/card/port ${lib.getExe pkgs.losos-draws-with-card} org.derisk.windows";
      # It ends with each Windows, and is there for the next. 3 is its word
      # for a PC with no card that can draw for Windows.
      Restart = "always";
      RestartSec = 2;
      RestartPreventExitStatus = 3;
      SuccessExitStatus = 3;
      CacheDirectory = "losos-windows-card";
      # Mesa's drivers, and NVIDIA's own.
      Environment = [
        "MESA_SHADER_CACHE_DIR=%C/losos-windows-card"
        "__GL_SHADER_DISK_CACHE_PATH=%C/losos-windows-card"
      ];
      NoNewPrivileges = true;
      LockPersonality = true;
      RestrictAddressFamilies = "AF_UNIX";
      SystemCallArchitectures = "native";
      SystemCallFilter = [
        "@system-service"
        "~@privileged"
        "@sandbox"
      ];
      SystemCallErrorNumber = "EPERM";
      LimitCORE = 0;
    };
  };
}
