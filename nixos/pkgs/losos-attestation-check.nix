# Says whether GitHub's attestation of a release holds (src/losos-attestation,
# docs/releases.md, "Attestations"). losos-release-attested.nix fetches the
# attestation and runs this.
{ lib, losos-workspace }:

losos-workspace.member {
  pname = "losos-attestation-check";
  # With the library's tests, which the workspace builds only with a program.
  cargoTestExtraArgs = "-p losos-attestation";

  meta = {
    description = "Says whether GitHub attested a release's manifest";
    license = lib.licenses.agpl3Plus;
    mainProgram = "losos-attestation-check";
    platforms = lib.platforms.linux;
  };
}
