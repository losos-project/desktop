# What boot.nix and boot-bios.nix share: a node that boots
# the real image as firmware would, from its own disk, and the start of a
# test script that gives it that disk.
{ self }:

rec {
  node =
    { lib, pkgs, ... }:
    {
      imports = [ self.nixosModules.default ];

      losos.version = "1";

      # The layout a release has, shim and MokManager in front of Limine, with
      # the certificate of a key made for the tests. Unsigned, as a release's
      # build is: signing inside the build hid that the Limine in /usr has no
      # signature. The firmware here has Secure Boot off, so shim starts
      # Limine without checking it; secure-boot.nix signs a copy of the disk
      # as CI does and boots it with Secure Boot on.
      losos.secureBoot.certificate = "${import ./secure-boot-key.nix { inherit pkgs; }}/cert.pem";

      # The boot tests build three disks from the image, and the guest
      # template in each was what ran CI's runner out of space; booting the
      # image does not use it, and tests/machines.nix tests it on its own.
      losos.machines.templates = false;

      # First-boot setup waits on the seat for a person, which a test has
      # none of. The user is created by the test script instead.
      services.homed.promptOnFirstBoot = lib.mkForce false;
      systemd.services.derisk-setup.enable = false;

      # The image's own disk, instead of the test driver's kernel with the
      # host's store mounted in.
      virtualisation = {
        directBoot.enable = false;
        mountHostNixStore = false;
        useEFIBoot = lib.mkDefault true;
        fileSystems = lib.mkVMOverride { };
        memorySize = lib.mkDefault 3072;
        # The network's machine starts inside this one. With a single
        # processor, on GitHub's older AMD runners, it left so little of it
        # that unlocking a home took three minutes, and PAM waits two.
        cores = lib.mkDefault 4;
        # A second disk, which boot.nix gives a losos-swap partition of its
        # own to check swap stays on the disk that booted.
        emptyDiskImages = lib.mkDefault [ 64 ];
      };

      # The VM's first-boot disk is /dev/vda. Repart cannot infer it from
      # /sysroot before the root partition exists.
      boot.initrd.systemd.repart.device = "/dev/vda";
      boot.initrd.systemd.services.systemd-repart.after = lib.mkForce [ "dev-vda.device" ];

      # The VM module empties swapDevices with the same override it uses on
      # fileSystems. Put back what swap.nix gives the real image, so the test
      # boots the same fstab and zswap has the backing device it asserts on.
      swapDevices = lib.mkVMOverride [
        {
          device = "/dev/mapper/swap";
          options = [ "nofail" ];
        }
      ];
    };

  # A copy-on-write disk backed by the image, grown so first boot has room
  # for slot B, root, /home and swap: with 16G slots that is about 45G plus
  # swap.
  disk = diskOfSize "64G";
  diskOfSize = size: machine: ''
    import os
    import subprocess
    import tempfile

    tmp = tempfile.NamedTemporaryFile()
    subprocess.run([
      "${machine.virtualisation.qemu.package}/bin/qemu-img", "create",
      "-f", "qcow2", "-F", "raw",
      "-b", "${machine.system.build.disk}/${machine.image.filePath}",
      tmp.name, "${size}",
    ], check=True)
    os.environ["NIX_DISK_IMAGE"] = tmp.name
  '';

  # For a test that acts as alice in her session: `alice` runs a command there.
  asAlice = ''
    uid = 60001
    runtime = f"/run/user/{uid}"

    # As alice, in her session's user manager. The image has no su
    # (accounts.nix), so runuser, as boot.nix uses.
    def alice(command, **kwargs):
        return machine.succeed(
            f"runuser -u alice -- env XDG_RUNTIME_DIR={runtime}"
            f" DBUS_SESSION_BUS_ADDRESS=unix:path={runtime}/bus sh -c "
            + shlex.quote(command),
            **kwargs,
        )
  '';

  # `nudge` and `wait`, for a test that sits longer than derisk lets a person.
  keepAwake = ''
    # A key that types nothing, so the desktop never sees the person go
    # idle: the setup takes longer than derisk waits before dimming and
    # locking the screen, and the screenshots would show the lock screen.
    def nudge():
        machine.send_key("shift")

    def wait(seconds):
        for _ in range(seconds // 5):
            nudge()
            machine.sleep(5)
  '';

  # `boot`, for a test whose VM may hang before it has a shell.
  bootWithRetries = ''
    class Stuck(Exception):
        pass

    def stuck(signum, frame):
        raise Stuck()

    def boot():
        # The VM can hang before it has a shell (a kernel stuck loading
        # modules; a disk whose partition links never came up): the driver
        # waits for the shell with no limit and a run used its whole hour
        # on it. A boot of fifteen minutes is not coming; start it again.
        signal.signal(signal.SIGALRM, stuck)
        for attempt in range(3):
            signal.alarm(900)
            try:
                machine.wait_for_unit("multi-user.target")
                return
            except Stuck:
                print(f"the VM had not booted after 15 minutes (try {attempt + 1} of 3)", flush=True)
                machine.crash()
            finally:
                signal.alarm(0)
        raise Exception("the VM did not boot in three tries")
  '';
}
