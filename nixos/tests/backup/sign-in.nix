# The backup test's sign-in (../backup.nix): the box chosen, then LosOS cloud
# and LosOS Repos.
{
  boxName,
  cloudPassword,
  forgejo,
}:

''
  with subtest("choosing the box pins its certificate"):
      fingerprint = alice("losos-backup choose ${boxName}").strip()
      expected = desktop.succeed(
          "curl -s http://${boxName}/setup/losos-ca.crt | openssl x509 -noout -fingerprint -sha256 | cut -d= -f2"
      ).strip()
      assert fingerprint == expected, (fingerprint, expected)

  with subtest("signing in to LosOS cloud with a password and to LosOS Repos with a token"):
      desktop.fail("su - alice -c 'printf wrong | losos-backup sign-in cloud alice'")
      alice("printf ${cloudPassword} | losos-backup sign-in cloud alice")
      # LosOS Repos takes no passwords: a token made in its settings.
      token = box.succeed(
          "su -s /bin/sh forgejo -c '${forgejo} --work-path /var/lib/forgejo"
          " --config /var/lib/forgejo/custom/conf/app.ini admin user generate-access-token"
          " --username alice --token-name backups --scopes write:repository,write:user --raw'"
      ).strip().splitlines()[-1]
      desktop.fail("su - alice -c 'printf wrong | losos-backup sign-in git'")
      alice(f"printf {token} | losos-backup sign-in git")
      alice("losos-backup on")
      status = json.loads(alice("losos-backup status"))
      assert status["cloud"] == "alice" and status["git"] == "alice" and status["enabled"], status
      assert status["routed"] is False, status
      assert "${cloudPassword}" not in alice("cat ~/.config/losos-backup/*")
      assert alice("stat -c %a ~/.config/losos-backup/secrets.json").strip() == "600"
''
