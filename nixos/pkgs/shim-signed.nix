# shim and MokManager as Fedora ships them, signed by Microsoft's UEFI CA,
# which is what lets a PC with Secure Boot on and only the keys it came with
# start LosOS (docs/secure-boot.md). shim starts Limine once Limine's signature
# checks against a certificate in the machine's MOK list, and MokManager is
# where a person puts LosOS's certificate on that list.
#
# Fedora's rather than a build of nixpkgs' shim-unsigned: only Microsoft can
# make a shim the firmware trusts, and it signs a distribution's shim after
# that distribution's build has passed rhboot/shim-review. LosOS has not
# been through that review (docs/not-done.md), so it uses a shim that has.
# The x86_64 one is signed by both Microsoft UEFI CAs, 2011's and 2023's;
# the arm64 one by 2023's alone, which PCs sold before it may not trust.
#
# Pinned by hash from Fedora's build system, and only the two EFI programs
# are kept. The release has to be one that exists there: the pin used to name
# 16.1-10, which Fedora never built (its 16.1 builds are 2, 5, 6, 6.1 and 7),
# so every image build failed fetching it.
{
  lib,
  stdenvNoCC,
  fetchurl,
  rpmextract,
}:

let
  # Fedora's architecture names, and shim's for the EFI programs.
  arch =
    {
      x86_64 = {
        rpm = "x64";
        machine = "x86_64";
        efi = "x64";
        hash = "sha256-ChGfNIjl2ifKVcGGTujhMa+l7PJ2iThboJuAXrAN1gg=";
      };
      aarch64 = {
        rpm = "aa64";
        machine = "aarch64";
        efi = "aa64";
        hash = "sha256-M1l9JwduLdQu8Sx4JThmbymTgDtgsql2GVDyEppu0dU=";
      };
    }
    .${stdenvNoCC.hostPlatform.parsed.cpu.name};
in
stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "shim-signed";
  version = "16.1-7";

  src = fetchurl {
    url = "https://kojipkgs.fedoraproject.org/packages/shim/16.1/7/${arch.machine}/shim-${arch.rpm}-${finalAttrs.version}.${arch.machine}.rpm";
    inherit (arch) hash;
  };

  nativeBuildInputs = [ rpmextract ];

  unpackPhase = ''
    rpmextract $src
  '';

  installPhase = ''
    dir=usr/lib/efi/shim/${finalAttrs.version}/EFI/fedora
    install -D -m 0644 $dir/shim${arch.efi}.efi $out/shim${arch.efi}.efi
    install -D -m 0644 $dir/mm${arch.efi}.efi $out/mm${arch.efi}.efi
  '';

  # Signed EFI programs: changing a byte breaks the signature.
  dontFixup = true;

  passthru = { inherit (arch) efi; };

  meta = {
    description = "Fedora's Microsoft-signed shim and MokManager";
    homepage = "https://github.com/rhboot/shim";
    license = lib.licenses.bsd2;
    platforms = [
      "x86_64-linux"
      "aarch64-linux"
    ];
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
})
