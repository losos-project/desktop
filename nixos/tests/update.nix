# `losos-system update` (update.nix, system-control.nix) against a channel of
# the test's own: it returns when the update has ended and fails when that
# failed, a download that broke off does not stand in the way of the next
# try, and only LosOS's key signs an update. The disk is a second one, with
# the two slots of each kind an installed system has, and the UKI goes to the
# root filesystem in place of $BOOT.
{ common }:

{ ... }:

{
  name = "losos-desktop-update";

  # losos-adblock from the OS's overlay: the derivation the image builds.
  node.pkgsReadOnly = false;

  nodes.machine =
    {
      config,
      lib,
      pkgs,
      ...
    }:
    let
      channel = import ./update-channel.nix {
        inherit pkgs;
        inherit (config.system.image) id;
        inherit (config.losos) arch;
      };
    in
    {
      imports = [
        common.nixosModules.system-control
        ../modules/options.nix
        ../modules/release-attestation.nix
        ../modules/release-key.nix
        ../modules/system-control.nix
        ../modules/adblock.nix
        ../modules/update-source.nix
        ../modules/update.nix
      ];
      nixpkgs.overlays = [ (import ../pkgs) ];

      system.image = {
        id = "losos-desktop";
        version = "1";
      };
      losos.version = "1";
      losos.update.pubring = channel.releases.pubring;

      virtualisation.emptyDiskImages = [ 64 ];
      systemd.sysupdate.transfers = {
        "10-usr-verity".Target.Path = lib.mkForce "/dev/vdb";
        "20-usr".Target.Path = lib.mkForce "/dev/vdb";
        "30-uki".Target.PathRelativeTo = lib.mkForce "root";
      };
      # Only when the test says so.
      systemd.timers.systemd-sysupdate-update.enable = false;

      # In place of losos-update-source, which reads GitHub.
      systemd.sockets.losos-update-source.enable = false;
      systemd.services.channel.serviceConfig.ExecStart = channel.serve;
      environment.etc."releases".source = channel.releases;
      environment.etc."vendor.pgp".source = channel.releases.vendorKeyring;
      environment.systemPackages = [ pkgs.gnupgMinimal ];

      losos.adblock.lists = lib.mkForce [ "/etc/losos-adblock/test-list" ];
      environment.etc."losos-adblock/test-list".text = ''
        ||github.com^
        ||github.io^
        ||githubusercontent.com^
      '';
    };

  testScript =
    { nodes, ... }:
    let
      inherit (nodes.machine.losos) arch;
      systemd = "${nodes.machine.systemd.package}/lib/systemd";
    in
    ''
      def slot(number):
          """A partition's label, and whether it is a finished slot."""
          label = machine.succeed(f"sfdisk --part-label /dev/vdb {number}").strip()
          kind = machine.succeed(f"sfdisk --part-type /dev/vdb {number}").strip()
          return label, kind == kinds[number]

      machine.wait_for_unit("multi-user.target")
      # The running version in the first slot of each kind, as on a new disk.
      machine.succeed(
          "printf '%s\\n' 'label: gpt'"
          " 'size=4M, type=\"Linux /usr verity (x86-64)\", name=losos-desktop_1'"
          " 'size=4M, type=\"Linux /usr (x86-64)\", name=losos-desktop_1'"
          " 'size=4M, type=\"Linux /usr verity (x86-64)\", name=_empty'"
          " 'size=4M, type=\"Linux /usr (x86-64)\", name=_empty' | sfdisk /dev/vdb"
      )
      machine.succeed("udevadm settle")
      kinds = {n: machine.succeed(f"sfdisk --part-type /dev/vdb {n}").strip() for n in range(1, 5)}
      machine.succeed("mkdir -p /EFI/Linux && touch /EFI/Linux/losos-desktop_1.efi")
      machine.succeed("ln -s /etc/releases/2 /run/channel")

      with subtest("an update that cannot reach its channel is a failure"):
          output = machine.fail("losos-system update 2>&1")
          assert "systemd-sysupdate-update.service: failed" in output, output
          assert slot(3) == ("_empty", True), slot(3)

      machine.succeed("systemctl start channel.service")
      machine.wait_for_open_port(8485)

      with subtest("a download that breaks off is a failure, and starts no other version"):
          machine.succeed("touch /run/cut")
          machine.fail("losos-system update --reboot")
          # Marked partial, which `systemd-sysupdate reboot` takes for a new version.
          assert slot(3) == ("losos-desktop_2", False), slot(3)
          reboot = "systemctl show --property=InactiveExitTimestampMonotonic --value"
          machine.succeed(f"test $({reboot} systemd-sysupdate-reboot.service) = 0")

      with subtest("the next try installs that version, and is done when it returns"):
          machine.succeed("rm /run/cut")
          # The top bar reads how far it is (indicators.nix), as anybody can.
          machine.succeed(
              "runuser -u nobody -- sh -c 'until systemctl show --property=StatusText --value"
              " systemd-sysupdate-update | grep \"^Updating to\"; do sleep 0.1; done'"
              " > /run/seen 2>&1 &"
          )
          machine.succeed("losos-system update")
          machine.succeed("grep \"^Updating to '2'\" /run/seen")
          assert slot(3) == ("losos-desktop_2", True), slot(3)
          assert slot(4) == ("losos-desktop_2", True), slot(4)
          machine.succeed("cmp --bytes=1M /dev/vdb3 /run/channel/${arch.usrVerity}")
          machine.succeed("cmp --bytes=1M /dev/vdb4 /run/channel/${arch.usr}")
          machine.succeed("grep -qx 'UKI 2' /EFI/Linux/losos-desktop_2+3*.efi")
          # The version to fall back to is still there.
          assert slot(1) == ("losos-desktop_1", True), slot(1)

      with subtest("a key in systemd's own keyring signs no update"):
          machine.succeed("ln -sfn /etc/releases/3 /run/channel")
          machine.succeed("mount --bind /etc/vendor.pgp ${systemd}/import-pubring.pgp")
          # systemd itself would take it.
          assert "3" in machine.succeed("${systemd}/systemd-sysupdate list").split()
          machine.fail("losos-system update")
          assert slot(1) == ("losos-desktop_1", True), slot(1)

      with subtest("no filter list blocks where updates come from"):
          machine.succeed("systemctl start losos-adblock-update.service")
          assert ": blocked by" in machine.succeed("losos-adblock check someone-else.github.io")
          for host in ["losos-project.github.io", "github.com", "release-assets.githubusercontent.com"]:
              # Its exit status says whether any name is blocked.
              assert ": allowed by" in machine.fail(f"losos-adblock check {host}")
    '';
}
