# The gaming machine (gaming.nix, docs/gaming-machine.md), as far as a test
# VM goes: it has one emulated card and no IOMMU, so nothing can be moved
# to vfio-pci and the machine cannot start. What
# is checked is that the card is listed and refused for the right reasons,
# that a boot with a card reserved carries on when it cannot go, and that
# the machine losos-gaming would define is one the machines' keeper takes,
# with its firmware there and nothing on it that says virtual machine.
{ ... }:

{
  name = "losos-desktop-gaming";

  # losos-gaming from the OS's overlay: the derivation the image builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    { ... }:
    {
      imports = [
        ../modules/machine-keeper.nix
        ../modules/gaming.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];
      virtualisation.memorySize = 2048;
    };

  testScript = ''
    import json

    def kept(path):
        """Has the keeper keep the definition in the file, as root: nobody is asked."""
        keeper = "org.losos.Machines /org/losos/Machines org.losos.Machines"
        machine.succeed(f'busctl call {keeper} Define s "$(cat {path})"')
        machine.succeed("losos-gaming status | grep -qx 'The gaming machine is shut off.'")

    machine.wait_for_unit("multi-user.target")
    machine.succeed("losos-gaming status | grep -qx 'There is no gaming machine.'")

    with subtest("the one card is listed and stays with the desktop"):
        gpus = json.loads(machine.succeed("losos-gaming gpus --json"))
        assert len(gpus["gpus"]) == 1, gpus
        card = gpus["gpus"][0]
        assert card["boot_vga"], card
        assert "IOMMU is off" in card["refused"], card
        assert gpus["suggested"] is None, gpus
        address = card["address"]
        machine.fail(f"systemctl start losos-gaming-reserve@{address}.service")
        machine.fail("test -e /var/lib/losos-gaming/gpu")

    with subtest("a reserved card that cannot go leaves the boot alone"):
        machine.succeed(f"mkdir -p /var/lib/losos-gaming && echo {address} > /var/lib/losos-gaming/gpu")
        machine.succeed("systemctl restart losos-gaming-bind.service")
        machine.succeed("systemctl is-active losos-gaming-bind.service")
        machine.fail("test -e /run/losos-gaming/functions")
        out = machine.succeed("journalctl -u losos-gaming-bind.service")
        assert "stays on the host" in out, out
        machine.succeed("systemctl start losos-gaming-reserve@none.service")
        machine.fail("test -e /var/lib/losos-gaming/gpu")

    with subtest("the machine's definition is one the keeper takes"):
        machine.succeed("test -s /etc/losos-gaming/OVMF_CODE.fd")
        machine.succeed("test -s /etc/losos-gaming/OVMF_VARS.ms.fd")
        machine.succeed("stat -c %U:%G:%a /dev/shm/looking-glass | grep -qx root:wheel:660")
        # As bind would have left it with a card: its two functions.
        machine.succeed("mkdir -p /run/losos-gaming && printf '0000:01:00.0\\n0000:01:00.1\\n' > /run/losos-gaming/functions")
        for screen, installing in [
            ("looking-glass", ""),
            ("looking-glass", " --installing"),
            ("monitor", ""),
        ]:
            machine.succeed(f"losos-gaming xml {screen}{installing} > /tmp/gaming.xml")
            kept("/tmp/gaming.xml")
            xml = machine.succeed("cat /tmp/gaming.xml")
            for expected in [
                "<hidden state='on'/>",
                "<vendor_id state='on' value='LososGaming'/>",
                "<smbios mode='host'/>",
                "mode='host-passthrough'",
                "/etc/losos-gaming/OVMF_VARS.ms.fd",
                "<tpm model='tpm-crb'>",
                "managed='no'",
                "bus='0x01' slot='0x00' function='0x1'",
            ]:
                assert expected in xml, f"{expected} is not in {xml}"
            assert "virtio" not in xml, xml
            assert ("<model type='vga'/>" in xml) == bool(installing), xml
            assert ("<shmem name='looking-glass'>" in xml) == (screen == "looking-glass"), xml

    with subtest("the Linux machine is one the keeper takes, with an IOMMU and none of Windows' interfaces"):
        for installing in ["", " --installing"]:
            machine.succeed(f"losos-gaming xml --linux{installing} > /tmp/gaming-linux.xml")
            kept("/tmp/gaming-linux.xml")
            xml = machine.succeed("cat /tmp/gaming-linux.xml")
            for expected in [
                "<iommu model='intel'>",
                "caching_mode='on'",
                "<ioapic driver='qemu'/>",
                "<hidden state='on'/>",
                "<smbios mode='host'/>",
                "secure='yes'",
                "/etc/losos-gaming/OVMF_VARS.ms.fd",
                "<tpm model='tpm-crb'>",
                "os='linux'",
                "managed='no'",
            ]:
                assert expected in xml, f"{expected} is not in {xml}"
            assert "hyperv" not in xml and "virtio" not in xml, xml

    with subtest("the Linux machine refuses a screen it cannot draw on, and a CD of Windows'"):
        status, out = machine.execute("losos-gaming create --linux --screen looking-glass 2>&1")
        assert status != 0 and "screen plugged into the card" in out, out
        status, out = machine.execute("losos-gaming create --linux --cd /tmp/windows.iso 2>&1")
        assert status != 0 and "takes no --cd" in out, out
  '';
}
