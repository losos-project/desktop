# The company test's start (../company.nix): a computer nobody joined, and who
# may join it to the box.
{
  boxName,
  adaPassword,
  bobPassword,
  directoryToken,
}:

''
  with subtest("a computer nobody joined has no company accounts"):
      ok, out = pam("ada", "${adaPassword}")
      assert not ok, out
      assert json.loads(desktop.succeed("losos-login-bridge status")) == {"joined": None}

  fingerprint = desktop.succeed("losos-login-bridge fingerprint ${boxName}").strip()
  expected = desktop.succeed(
      "curl -s http://${boxName}/setup/losos-ca.crt | openssl x509 -noout -fingerprint -sha256 | cut -d= -f2"
  ).strip()
  assert fingerprint == expected, (fingerprint, expected)

  with subtest("only an administrator here, as one of the box's, joins it"):
      out = desktop.fail(
          f"printf '%s\\n' ${adaPassword} | runuser -u eve -- losos-login-bridge join ${boxName} {fingerprint} ada"
      )
      assert "Only an administrator" in out, out
      out = desktop.fail(
          f"printf '%s\\n' ${bobPassword} | losos-login-bridge join ${boxName} {fingerprint} bob"
      )
      assert "does not administer" in out, out
      out = desktop.fail(
          "printf '%s\\n' ${adaPassword} | losos-login-bridge join ${boxName} 00:11 ada"
      )
      assert "not the one you compared" in out, out
      joined = json.loads(desktop.succeed(
          f"printf '%s\\n' ${adaPassword} | losos-login-bridge join ${boxName} {fingerprint} ada"
      ))["joined"]
      assert joined["realm"] == "office", joined
      assert joined["gateway"]["url"] == "http://gateway.local:8443", joined
      assert joined["joinedBy"] == "ada", joined
      desktop.succeed("test $(stat -c %a /var/lib/losos-login-bridge/joined.json) = 644")
      # The box's token for its people list: root's alone.
      desktop.succeed("test $(stat -c %a /var/lib/losos-login-bridge/directory-token) = 600")
      desktop.succeed("grep -qx '${directoryToken}' /var/lib/losos-login-bridge/directory-token")
''
