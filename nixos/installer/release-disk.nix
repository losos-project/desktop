# A disk that holds a release, for an install that cannot reach the channel.
# session.nix tells the backend where it is mounted.
{ utils, ... }:

let
  # Where a release disk is mounted, when one is attached.
  releaseDisk = "/run/losos/release";
in
{
  _module.args = { inherit releaseDisk; };

  # A release disk: any filesystem labelled LOSOS-RELEASE holding a release's
  # files (SHA256SUMS, SHA256SUMS.gpg and what they list), which the installer
  # then installs from instead of the channel. It is for a machine that cannot
  # reach the channel, such as a VM behind a network that re-signs TLS with
  # its own authority. udev starts the mount when such a disk appears, at boot
  # or plugged in later, so a boot without one waits for nothing. A boot-time
  # mount with a device timeout gave up before udev had named a disk that was
  # there all along, and x-systemd.wanted-by= in fstab is not acted on for a
  # device unit.
  systemd.mounts = [
    {
      what = "/dev/disk/by-label/LOSOS-RELEASE";
      where = releaseDisk;
      type = "auto";
      options = "ro";
    }
  ];
  services.udev.extraRules = ''
    SUBSYSTEM=="block", ENV{ID_FS_LABEL}=="LOSOS-RELEASE", ENV{SYSTEMD_WANTS}+="${utils.escapeSystemdPath releaseDisk}.mount"
  '';
}
