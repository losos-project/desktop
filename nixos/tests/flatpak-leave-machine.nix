# Out of the Flatpak machine (flatpak-leave-machine.sh, docs/app-machines.md):
# at an administrator's sign-in their apps are installed on the host, their
# data and files come over, what the host had is kept, and the machine is
# gone while its disk is not.
#
# The machine is a stand-in, a BusyBox with QEMU's agent and a home folder,
# made from the same template as far as its description says. It runs under
# TCG (machines.nix says why). There is no Flathub, so `flatpak` on both
# sides is a stand-in too, and records what it is asked to install. A network
# that goes away half way is flatpak-leave-offline.nix's.
{ ... }:

{
  name = "losos-desktop-flatpak-leave-machine";

  node.pkgsReadOnly = false;

  nodes.machine =
    { config, pkgs, ... }:
    let
      guest = config.losos.busyboxGuests.flatpak;
      inherit (pkgs.writers) writeBash;
      home = writeBash "make-home" ''
        mkdir -p /run/current-system/sw /home/user/.var/app /root /etc
        ln -s /bin /run/current-system/sw/bin
        cd /home/user
        for app in org.example.One org.example.Two; do
          mkdir -p .var/app/$app/data
          echo "from the machine" > .var/app/$app/data/kept
        done
        # Not an ID, and an app whose data would lead out of its folder.
        ln -s /home/alice/.ssh .var/app/org.example.Link
        mkdir -p .local/share/flatpak/overrides .cache Documents
        printf '[Context]\nshared=!network;\n' > .local/share/flatpak/overrides/org.example.One
        echo big > .cache/not-this
        echo "a letter" > Documents/letter.txt
      '';
      agent = writeBash "agent" ''
        until port=$(ls /dev/vport*p* 2> /dev/null); do sleep 1; done
        exec qemu-ga -m virtio-serial -p "$port" -t /run
      '';
      guestFlatpak = pkgs.writeShellScriptBin "flatpak" ''
        printf '%s\n' org.example.One org.example.Two org.example.Link '../../evil' '--user'
      '';
      domain = pkgs.writeText "flatpak.xml" ''
        <domain type="kvm">
          <name>flatpak</name>
          <metadata>
            <pm:machine xmlns:pm="https://losos-project.github.io/pm/machine/1">
              <pm:template name='losos-flatpak' digest='0'/>
            </pm:machine>
          </metadata>
          <memory unit="MiB">768</memory>
          <vcpu>1</vcpu>
          <os>
            <type machine="q35">hvm</type>
            <kernel>${guest.build.kernel}</kernel>
            <initrd>${guest.build.initrd}</initrd>
            <cmdline>${guest.build.cmdline}</cmdline>
          </os>
          <features><acpi/></features>
          <devices>
            <disk type="file" device="disk">
              <source file="/var/lib/libvirt/images/flatpak.raw"/>
              <target dev="vda" bus="virtio"/>
            </disk>
            <channel type="unix">
              <target type="virtio" name="org.qemu.guest_agent.0"/>
            </channel>
          </devices>
        </domain>
      '';
    in
    {
      imports = [
        ./emulated-guests.nix
        ../modules/busybox-guests.nix
        ../modules/flatpak-apps.nix
        ../modules/machine-keeper.nix
      ];
      nixpkgs.overlays = [
        (import ../pkgs)
        (final: _: {
          losos-app-machine.flatpak = final.writeShellScriptBin "flatpak" ''
            case $1 in
              remotes) echo flathub ;;
              remote-ls) [ ! -e ~/offline ] && echo org.example.One ;;
              info) grep -qx "$2" ~/installed 2> /dev/null ;;
              install) echo "''${@: -1}" >> ~/installed ;;
            esac
          '';
        })
      ];

      losos.busyboxGuests.flatpak = {
        init = "${agent}";
        packages = [
          pkgs.bashInteractive
          pkgs.coreutils
          pkgs.gnutar
          pkgs.qemu_kvm.ga
          guestFlatpak
          # What the agent runs to turn the machine off.
          (pkgs.writeShellScriptBin "shutdown" "sync; exec busybox poweroff -f")
        ];
        modules = [
          "virtio_blk"
          "virtio_console"
        ];
        files."/etc/init.d/10-home" = home;
      };

      xdg.portal = {
        enable = true;
        extraPortals = [ pkgs.xdg-desktop-portal-gtk ];
        config.common.default = "gtk";
      };
      services.flatpak.enable = true;
      systemd.services.flatpak-flathub.enable = false;
      systemd.services.flatpak-flatpark.enable = false;

      users.users.alice = {
        isNormalUser = true;
        extraGroups = [ "wheel" ];
        linger = true;
      };
      environment.etc."flatpak.xml".source = domain;
      virtualisation = {
        cores = 2;
        diskSize = 4096;
        memorySize = 2560;
      };
    };

  testScript = ''
    ask = "busctl call org.losos.Machines /org/losos/Machines org.losos.Machines"
    definition = "/var/lib/losos-machine-definitions/flatpak/machine.xml"
    disk = "/var/lib/libvirt/images/flatpak.raw"
    leave = "systemctl --user -M alice@ start --wait losos-flatpak-leave-machine.service"

    machine.wait_for_unit("multi-user.target")
    machine.wait_for_unit("user@1000.service")

    with subtest("without the machine there is nothing to do"):
        machine.succeed(leave)
        machine.fail("test -e /home/alice/installed")

    machine.succeed(
        f"truncate -s 64M {disk}",
        f'{ask} Define s "$(cat /etc/flatpak.xml)"',
        "install -d -o alice -g users /home/alice/.var /home/alice/.var/app"
        " /home/alice/.var/app/org.example.One /home/alice/.ssh",
        "echo older > /home/alice/.var/app/org.example.One/older",
        "chown -R alice:users /home/alice/.var",
    )

    with subtest("without Flathub the machine is left as it is"):
        machine.succeed("touch /home/alice/offline", leave)
        machine.succeed(f"test -e {definition}")
        machine.fail("systemctl is-active losos-machine@flatpak.service")
        machine.fail("test -e /home/alice/installed")
        machine.succeed("rm /home/alice/offline")

    with subtest("the apps, their data and the person's files come over"):
        try:
            machine.succeed(leave, timeout=1500)
        finally:
            print(machine.execute("journalctl --no-pager _SYSTEMD_USER_UNIT=losos-flatpak-leave-machine.service")[1])
            print(machine.execute("journalctl --no-pager -u losos-machine@flatpak.service")[1])
        installed = machine.succeed("cat /home/alice/installed").split()
        assert installed == ["org.example.Link", "org.example.One", "org.example.Two"], installed
        for app in ["One", "Two"]:
            machine.succeed(f"grep -qx 'from the machine' /home/alice/.var/app/org.example.{app}/data/kept")
        machine.succeed(
            "grep -qx 'a letter' '/home/alice/From the Flatpak machine/Documents/letter.txt'",
            "grep -qx 'shared=!network;' /home/alice/.local/share/flatpak/overrides/org.example.One",
        )
        machine.fail("test -e '/home/alice/From the Flatpak machine/.cache'")

    with subtest("a link in place of an app's data stays behind"):
        machine.fail("test -L /home/alice/.var/app/org.example.Link")

    with subtest("nothing is lost"):
        machine.succeed("grep -qx older /home/alice/.var/app.before/org.example.One/older")
        machine.fail(f"test -e {definition}")
        machine.succeed(f"test -e {disk}")
        machine.fail("systemctl is-active losos-machine@flatpak.service")
        assert machine.succeed("ls -A /home/alice/.var/app").split() == ["org.example.One", "org.example.Two"]
  '';
}
