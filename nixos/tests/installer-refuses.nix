# The installer turns down a release that only GPG signed, and one that GitHub
# did not attest, and says so while the disk is still as it was
# (src/losos-installer/src/signature.rs and attestation.rs). A piece of
# installer-boot.nix's script; `install` is its install onto /dev/vdb.
{ install }:

''
  def refuses(kept, reason):
      """A release disk with only the `kept` files leaves the disk alone."""
      machine.succeed("mkdir /run/lacking")
      files = " ".join("/run/losos/release/" + name for name in kept)
      machine.succeed(f"cp {files} /run/lacking")
      machine.succeed("mount --bind /run/lacking /run/losos/release")
      before = machine.succeed("sfdisk --dump /dev/vdb")
      machine.execute(${builtins.toJSON install}, timeout=300)
      print(machine.succeed("cat /tmp/install.log"))
      machine.succeed(f"grep '\"event\":\"failed\"' /tmp/install.log | grep -q '{reason}'")
      assert machine.succeed("sfdisk --dump /dev/vdb") == before, "the disk was changed"
      machine.succeed("umount /run/losos/release")
      machine.succeed("rm -r /run/lacking")

  signed_by_gpg = ["SHA256SUMS", "SHA256SUMS.gpg"]
  with subtest("a release the release key did not sign leaves the disk alone"):
      refuses(signed_by_gpg, "carries no SHA256SUMS.sig")
  with subtest("a release GitHub did not attest leaves the disk alone"):
      refuses([*signed_by_gpg, "SHA256SUMS.sig"], "GitHub does not confirm")
''
