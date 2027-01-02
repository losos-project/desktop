# Whether GitHub attested the release whose manifest this is:
#
#   losos-release-attested SHA256SUMS [ATTESTATION]
#
# ATTESTATION is a copy of GitHub's answer on a release disk. Without one that
# holds, the documentation site is asked, and then GitHub itself. Neither the
# copies nor the connection are trusted: losos-attestation-check takes only
# what leads to `roots`. `policy` is losos.release.attestation
# (release-attestation.nix), and the release is refused when nothing holds.
{
  lib,
  writeShellApplication,
  coreutils,
  curl,
  losos-attestation-check,
  policy,
}:

writeShellApplication {
  name = "losos-release-attested";
  runtimeInputs = [
    coreutils
    curl
    losos-attestation-check
  ];
  text = ''
    digest=$(sha256sum "$1")
    digest=''${digest%% *}
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    found=""

    holds() {
      found=yes
      losos-attestation-check ${
        lib.escapeShellArgs [
          policy.roots
          policy.certificates
          policy.signer
          policy.kind
          policy.repositoryId
          policy.manifest
        ]
      } "$digest" "$1" > /dev/null
    }

    if [ -n "''${2:-}" ] && holds "$2"; then exit 0; fi
    addresses=(${lib.escapeShellArgs policy.addresses})
    for address in "''${addresses[@]}"; do
      # Soon enough for sysupdate, which waits a minute for an answer.
      if curl --silent --show-error --fail --location --proto '=https' --globoff \
        --connect-timeout 5 --max-time 10 --max-filesize 4194304 \
        --output "$work/attestation" --url "''${address//\{digest\}/$digest}" > /dev/null &&
        holds "$work/attestation"; then
        exit 0
      fi
    done
    if [ -n "$found" ]; then
      echo "GitHub's attestation of this release does not hold, so it is not installed." >&2
    else
      echo "No attestation of this release by GitHub could be had, so it is not installed yet." >&2
    fi
    exit 1
  '';
}
