# The UKI: nixpkgs' with usrhash= on its command line
# (repart-verity-store.nix), and a second command line in it for schizo mode
# (schizo-kernel.nix), signed when the build has a key.
#
# The second one is a UKI profile: a .profile section and a .cmdline of its
# own, which systemd-stub takes in place of the first when it is started
# with "@1". The kernel and the initrd are there once. One signature covers
# both, and "@1" is the one argument the stub heeds with Secure Boot on.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.losos;
  sb = config.system.build.secureBoot;
  inherit (config.system.boot.loader) ukiFile;

  cmdline = "init=${config.system.build.toplevel}/init ${toString config.boot.kernelParams}";
  addonStub = "${config.systemd.package}/lib/systemd/boot/efi/addon${cfg.arch.efi}.efi.stub";

  main = pkgs.writeText "main.profile" "ID=main\n";
  schizo = pkgs.writeText "schizo.profile" ''
    ID=schizo
    TITLE=Schizo mode
  '';

  # ukify can sign as it builds, but then the step that reads the key
  # unsandboxed would be the one that reads the kernel, the initrd and the
  # rest too; the signing step reads one file (shim.nix). The kernel inside
  # is left unsigned: shim accepts it as part of the UKI it has already
  # checked.
  unsigned =
    pkgs.runCommand "${ukiFile}-unsigned"
      {
        nativeBuildInputs = [
          pkgs.buildPackages.jq
          pkgs.buildPackages.systemdUkify
        ];
      }
      ''
        usrhash=$(jq -er '.[] | select(.type=="${cfg.arch.usrVerity}") | .roothash' \
          ${config.system.build.intermediateImage}/repart-output.json)
        cmdline="${cmdline} usrhash=$usrhash"
        ukify build --stub=${addonStub} --profile=@${schizo} \
          --cmdline="$cmdline ${toString cfg.schizo.kernelParams}" --output=schizo.efi
        ukify build --config=${config.boot.uki.configFile} --profile=@${main} \
          --join-profile=schizo.efi --cmdline="$cmdline" --output=$out
      '';
in
{
  system.build.uki = lib.mkOverride 98 (
    pkgs.runCommand ukiFile { } ''
      mkdir $out
      cp ${if sb.signInBuild then sb.sign ukiFile unsigned else unsigned} $out/${ukiFile}
    ''
  );
}
