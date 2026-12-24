# The installer turns down a release that only GPG signed, and says so while
# the disk is still as it was (src/losos-installer/src/signature.rs). A piece
# of installer-boot.nix's script; `install` is its install onto /dev/vdb.
{ install }:

''
  with subtest("a release the release key did not sign leaves the disk alone"):
      machine.succeed("mkdir /run/unsigned")
      machine.succeed("cp /run/losos/release/SHA256SUMS /run/losos/release/SHA256SUMS.gpg /run/unsigned")
      machine.succeed("mount --bind /run/unsigned /run/losos/release")
      before = machine.succeed("sfdisk --dump /dev/vdb")
      machine.execute(${builtins.toJSON install}, timeout=300)
      print(machine.succeed("cat /tmp/install.log"))
      machine.succeed("grep '\"event\":\"failed\"' /tmp/install.log | grep -q 'not signed with the LosOS Desktop release key'")
      assert machine.succeed("sfdisk --dump /dev/vdb") == before, "the disk was changed"
      machine.succeed("umount /run/losos/release")
''
