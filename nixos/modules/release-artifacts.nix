# What a release uploads. The file names are the contract with update.nix:
# sysupdate matches them with MatchPattern, so the two are written from the
# same arch table and cannot drift.
#
#   system.build.updateImages      the files systemd-sysupdate downloads
#   system.build.releaseArtifacts  those, the disk image (image.nix), the
#                                  installer ISO (installer.nix) and the
#                                  Windows installer (windows-installer.nix),
#                                  with SHA256SUMS
#   system.build.releaseArtifacts.handover
#                                  the same for CI, which signs the disk image
#                                  before it compresses it: the image as it is,
#                                  and no SHA256SUMS yet
#
# The /usr halves are cut out of the finished disk image using the offsets
# repart itself reported, rather than built a second time, so the bytes
# sysupdate installs are the bytes the image boots. Their names carry the
# partition UUIDs repart derived from the verity root hash, because that is
# how the initrd finds /usr from usrhash= on the command line, and
# sysupdate gives a partition the UUID its source's name carries (@u).
{
  config,
  pkgs,
  ...
}:

let
  cfg = config.losos;
  inherit (cfg) arch version;
  inherit (config.system.boot.loader) ukiFile;

  id = config.system.image.id;

  # A release folder. `disk` puts the disk image in it, `sums` its manifest.
  releaseFolder =
    name:
    {
      disk,
      sums ? "",
      passthru ? { },
    }:
    let
      image = config.system.build.disk;
      raw = "${config.image.baseName}.raw";
      prefix = "${id}_${version}";
    in
    pkgs.runCommand "${prefix}-${name}"
      {
        nativeBuildInputs = with pkgs.buildPackages; [
          xz
        ];
        inherit passthru;
      }
      ''
        mkdir -p $out
        cd $out
        # -a would copy the update-images directory's 0555 mode onto $out;
        # after a cross-filesystem --link failure the fallback could not write.
        cp -a --no-preserve=ownership,mode --link ${config.system.build.updateImages}/. . 2>/dev/null \
          || cp -a --no-preserve=ownership,mode ${config.system.build.updateImages}/. .

        ${disk "${image}/${raw}" "${prefix}_${arch.name}.raw"}
        # A link, not a copy: the store already holds the ISO. Readers follow the
        # link (sha256sum, cp, a web server), and it keeps the ISO alive as
        # long as this output is.
        ln -s ${config.system.build.installerIso} ${prefix}_${arch.name}-installer.iso
        cp ${config.system.build.windowsInstaller}/bin/losos-windows-installer.exe \
          ${prefix}_${arch.name}-windows-installer.exe

        ${sums}
      '';
in
{
  # The UKI and the two /usr halves, cut and compressed once. The GitHub
  # release and the installer ISO's embedded squashfs both ship these bytes.
  # Cutting them again inside each consumer xz'd an 8G /usr twice per
  # architecture (about 16 minutes on a runner) and could hash two
  # different xz streams.
  system.build.updateImages =
    let
      image = config.system.build.disk;
      raw = "${config.image.baseName}.raw";
      prefix = "${id}_${version}";
    in
    pkgs.runCommand "${prefix}-update-images"
      {
        nativeBuildInputs = with pkgs.buildPackages; [
          jq
          xz
        ];
      }
      ''
        mkdir -p $out
        cd $out

        extract() {
          local type=$1 offset size uuid
          field() {
            jq -er --arg t "$type" ".[] | select(.type==\$t) | .$1" ${image}/repart-output.json
          }
          offset=$(field offset)
          size=$(field raw_size)
          uuid=$(field uuid)
          dd if=${image}/${raw} of="${prefix}_''${type}_$uuid.raw" bs=1M iflag=skip_bytes,count_bytes \
            skip="$offset" count="$size" status=none
          xz --threads=$NIX_BUILD_CORES "${prefix}_''${type}_$uuid.raw"
        }

        # Every installed disk has /usr slots of losos.usrSize, which cannot
        # grow, so a /usr larger than that is a release nothing can install
        # or update to. The nightlies from 22 October 2026 were: their
        # store passed 8G, and installs stopped at 97% with "File too
        # large".
        usr=$(jq -er '.[] | select(.type=="${arch.usr}") | .raw_size' ${image}/repart-output.json)
        slot=$(numfmt --from=iec ${cfg.usrSize})
        if [ "$usr" -gt "$slot" ]; then
          echo "/usr is $(numfmt --to=iec "$usr"), larger than its ${cfg.usrSize} update slot (losos.usrSize)" >&2
          exit 1
        fi
        echo "/usr is $(numfmt --to=iec "$usr") of its ${cfg.usrSize} slot"

        cp ${config.system.build.uki}/${ukiFile} ${prefix}_${arch.name}.efi
        # The kernel, initrd and command line Limine starts this version from
        # on a BIOS PC (uki-files.nix), named as sysupdate fetches them.
        cp ${config.system.build.ukiReleaseFiles}/* .
        ${config.system.build.limineRelease.copy "cp" "./"}
        extract ${arch.usr}
        extract ${arch.usrVerity}
      '';

  system.build.releaseArtifacts = releaseFolder "release" {
    disk = image: file: "xz --threads=$NIX_BUILD_CORES -c ${image} > ${file}.xz";
    sums = "sha256sum -- * > SHA256SUMS";
    # Compressing takes over 20 minutes, and signing changes the image, so
    # compressing it here too would be thrown away (ci.yml, `push`).
    passthru.handover = releaseFolder "release-handover" {
      disk = image: file: "ln -s ${image} ${file}";
    };
  };
}
