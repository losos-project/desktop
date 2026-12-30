# fwprep, which makes a system's root folder from what a person downloaded of
# it from Apple (docs/apple-systems.md#the-first-time). It runs on the PC
# itself, not in QEMU.
{
  lib,
  buildGoModule,
  source,
  patchutils,
  zlib,
}:

buildGoModule {
  pname = "apple-systems-firmware";
  version = "0.13.0";
  src = source;
  modRoot = "tools/fwprep";

  vendorHash = "sha256-5oQ2+JJSHsFWfAgEC8AYAQeuRvoqfEk512s6B6wqmHA=";
  overrideModAttrs.preBuild = "";
  nativeBuildInputs = [ patchutils ];
  buildInputs = [ zlib ];

  # Its APFS reader is go-apfs with these on top, as with-apfs.sh has it. Go leaves
  # tests out of a vendored module.
  preBuild = ''
    chmod -R u+w vendor
    for change in go-apfs.patch go-apfs-owner.patch go-apfs-meta.patch; do
      filterdiff --exclude="*_test.go" $change | patch -d vendor/github.com/blacktop/go-apfs -p1
    done
  '';

  # Nix's sandbox lets nothing set the setuid bit, which these four do.
  checkFlags = [
    "-skip=^(TestOTAPayload|TestExtractPreservesSetuidAndSetgid|TestJobCmdAddsAdminGroupToPreparedRoot|TestSealMacSystemFilesPreservesSetuid)$"
  ];

  meta = {
    description = "Prepares the firmware of Apple's systems to run on Linux";
    homepage = "https://github.com/tiann/iDroid";
    license = lib.licenses.gpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "fwprep";
  };
}
