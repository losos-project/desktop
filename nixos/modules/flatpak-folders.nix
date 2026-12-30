# The person's folders for the Flatpak apps that were published to have some,
# each behind a question (docs/flatpak-folders.md). The patched Flatpak puts
# them in an app's home (nixos/patches/flatpak-sandbox.patch) from
# $XDG_RUNTIME_DIR/losos-folders. Without this service apps start as well,
# with their own home and nothing else in it.
{ lib, pkgs, ... }:

{
  systemd.user.services.losos-folders = {
    description = "Folders for Flatpak apps, once you allow them";
    wantedBy = [ "default.target" ];
    # Not for the greeter and other accounts that no person uses.
    unitConfig.ConditionUser = "!@system";
    serviceConfig = {
      Type = "notify";
      # fusermount3, which mounts it for the person, has to be root's.
      Environment = "PATH=/run/wrappers/bin";
      # Not a RuntimeDirectory: systemd empties one, and the person's files
      # are in this one.
      ExecStartPre = [
        "-/run/wrappers/bin/fusermount3 -uz %t/losos-folders"
        "${pkgs.coreutils}/bin/mkdir -p %t/losos-folders"
      ];
      ExecStart = "${lib.getExe pkgs.losos-folders} %t/losos-folders";
      Restart = "on-failure";
      Slice = "session.slice";
      # Every file an app has looked at is held open, and every question
      # waits on a thread.
      LimitNOFILE = 524288;
      MemoryMax = "1G";
      TasksMax = 4096;
    };
  };
}
