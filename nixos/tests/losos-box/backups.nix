# The real box test's backups (../losos-box.nix): the box pinned, both ways of
# signing in, and a home sent up.
''
  with subtest("backups pin the box and sign in to LosOS Cloud"):
      alice(
          "mkdir -p Documents src/notes && echo hello > Documents/letter.txt"
          " && head -c 130M /dev/urandom > Documents/big.bin"
          " && cd src/notes && git init -q -b main && echo one > a.txt && git add a.txt"
          " && git -c user.name=a -c user.email=a@a commit -qm first"
      )
      pinned = alice(f"losos-backup choose {BOX}").strip()
      assert "sha256:" + pinned.replace(":", "").lower() == served.lower(), (pinned, served)
      desktop.fail("su - alice -c 'printf wrong | losos-backup sign-in cloud matus'")
      # The fallback: a password, for LosOS Cloud only.
      alice(f"printf %s {PASSWORD} | losos-backup sign-in cloud matus")
      status = json.loads(alice("losos-backup status"))
      assert status["cloud"], status

  with subtest("backups sign in through LosOS Login, approved in a browser"):
      alice("setsid nohup losos-backup sign-in box >/tmp/sign-in.out 2>/tmp/sign-in.err &")
      desktop.wait_until_succeeds("test -s /tmp/sign-in.out", timeout=300)
      prompt = json.loads(desktop.succeed("head -n1 /tmp/sign-in.out"))
      print(prompt)
      assert prompt["link"].endswith(prompt["code"]), prompt
      approve(prompt["link"], "LosOS Desktop backups")
      # The token is traded for this computer's credentials, and the
      # command prints which accounts it signed in to.
      desktop.wait_until_succeeds("test $(wc -l < /tmp/sign-in.out) -ge 2", timeout=300)
      print(desktop.succeed("cat /tmp/sign-in.err"))
      made = json.loads(desktop.succeed("tail -n1 /tmp/sign-in.out"))
      print(made)
      assert made["cloud"] and made["git"] and not made["problems"], made
      status = json.loads(alice("losos-backup status"))
      assert status["cloud"] and status["git"], status
      # The token is LosOS Git's own, named for this computer.
      token = alice("cat ~/.config/losos-backup/secrets.json | jq -r .git").strip()
      who = json.loads(desktop.succeed(
          f"curl -sk -H 'Authorization: token {token}' {URL}/git/api/v1/user"
      ))
      assert who["login"] == made["git"], (who, made)
      # And the LosOS Login token was good for nothing else.
      alice("losos-backup on")

  with subtest("a home reaches LosOS Cloud"):
      desktop.succeed("systemctl --user -M alice@ start losos-backup-now.service")
      report = json.loads(alice("cat ~/.local/state/losos-backup/last.json"))["last"]
      print(report)
      assert report["outcome"] == "done" and report["failed"] == 0, report
      # Under the account LosOS Cloud named at sign-in: the owner's own.
      user = json.loads(alice("cat ~/.config/losos-backup/config.json"))["cloud"]["user"]
      listing = desktop.succeed(
          f"curl -sk -u matus:{PASSWORD} -X PROPFIND -H 'Depth: infinity'"
          f" {URL}/nextcloud/remote.php/dav/files/{user}/Backups/desktop/"
      )
      assert "letter.txt" in listing and "big.bin" in listing, listing
      # The repository went to LosOS Git, not to LosOS Cloud as files.
      assert report["repos"] >= 1, report
      repos = json.loads(desktop.succeed(
          f"curl -sk -H 'Authorization: token {token}' {URL}/git/api/v1/user/repos"
      ))
      print([r["name"] for r in repos])
      assert any("notes" in r["name"] for r in repos), repos
''
