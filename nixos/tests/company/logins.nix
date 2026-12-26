# The company test's logins (../company.nix): the first makes the home, and the
# box, homed or the people list decides who gets in after.
{
  adaPassword,
  bobPassword,
  bobNewPassword,
  carolPassword,
}:

''
  with subtest("the first login makes the person's home, in the company's realm"):
      ok, out = pam("bob", "${bobPassword}")
      assert ok, out
      assert "Setting up this computer for Bob Builder" in out, out
      bob = record("bob")
      assert bob["realm"] == "office" and bob["realName"] == "Bob Builder", bob
      assert "wheel" not in bob.get("memberOf", []), bob
      ok, out = pam("ada", "${adaPassword}")
      assert ok, out
      ada = record("ada")
      assert "wheel" in ada["memberOf"] and ada["emailAddress"] == "ada@example.com", ada

  with subtest("LosOS Login refusing keeps them out"):
      ok, out = pam("bob", "not-the-password")
      assert not ok and "did not accept" in out, out
      ok, out = pam("nobody", "whatever")
      assert not ok, out

  with subtest("out of reach, homed decides for those who logged in before"):
      box.block()
      ok, out = pam("bob", "${bobPassword}")
      assert ok, out
      ok, out = pam("bob", "not-the-password")
      assert not ok, out
      ok, out = pam("carol", "${carolPassword}")
      assert not ok and "cannot reach LosOS Login" in out, out
      box.unblock()

  with subtest("a password changed at the box re-keys the home"):
      box_people("changed")
      ok, out = pam("bob", "${bobNewPassword}", "${bobPassword}")
      assert ok, out
      assert "previous password" in out, out
      desktop.succeed("PASSWORD=${bobNewPassword} homectl authenticate --no-ask-password bob")
      # homectl asks again on its terminal after a refused password, even
      # with --no-ask-password, and that prompt would land in the test's
      # own shell; so the old one runs with no terminal and a time limit.
      desktop.fail(
          "PASSWORD=${bobPassword} setsid -w timeout 60"
          " homectl authenticate --no-ask-password bob </dev/null >/dev/null 2>&1"
      )
      # And the next login goes straight through.
      ok, out = pam("bob", "${bobNewPassword}")
      assert ok and "previous password" not in out, out

  with subtest("someone the box disabled cannot log in while it can be asked"):
      box_people("disabled")
      ok, out = pam("bob", "${bobNewPassword}")
      assert not ok, out

  with subtest("between logins, the box's people list locks them out offline too"):
      desktop.succeed("systemctl start losos-login-bridge-sync.service")
      assert record("bob").get("locked") is True, record("bob")
      assert record("ada").get("locked") is not True, record("ada")
      box.block()
      ok, out = pam("bob", "${bobNewPassword}")
      assert not ok, out
      ok, out = pam("ada", "${adaPassword}")
      assert ok, out
      box.unblock()
''
