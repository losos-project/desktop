# The backup test's two runs (../backup.nix): what each sent, seen on the box.
{ gitPassword }:

''
  with subtest("files go to LosOS cloud, the repository to LosOS Repos"):
      report = back_up()
      assert report["uploaded"] == 2 and report["repos"] == 2 and report["failed"] == 0, report
      assert box.succeed(f"cat {files}/Documents/letter.txt").strip() == "hello"
      assert box.succeed(f"stat -c %s {files}/Documents/big.bin").strip() == str(150 << 20)
      box.fail(f"test -e {files}/.cache")
      box.fail(f"test -e {files}/src/notes")
      # The configs to a repository of their own, not LosOS cloud.
      assert report["configs"] >= 2 and report["configs_changed"], report
      box.fail(f"test -e {files}/.bashrc")
      box.fail(f"test -e {files}/.config")
      assert forgejo("desktop-config")["private"]
      assert forgejo("desktop-config/contents/.config/git/config")["type"] == "file"
      assert len(forgejo("desktop-config/commits")) == 1
      # The config that is a link went to git as one.
      link = forgejo("desktop-config/contents/.config/bashrc")
      assert link["type"] == "symlink" and link["target"] == "../.bashrc", link
      # The other link is in the list LosOS cloud keeps.
      links = box.succeed(f"cat {files}/.losos-backup-links.tsv")
      assert "\nDocuments/latest\tletter.txt\n" in links, links
      assert ".config/bashrc" not in links, links
      # The LFS object is there, once Forgejo sees the repository isn't empty.
      box.wait_until_succeeds(
          f"curl -sf -u alice:${gitPassword} http://127.0.0.1:3000/api/v1/repos/alice/media/media/video.bin"
          f" | sha256sum | grep -q ^{lfs_oid}"
      )
      repo = forgejo("notes")
      assert repo["private"], repo
      branches = {b["name"]: b["commit"]["message"].strip() for b in forgejo("notes/branches")}
      assert branches == {
          "main": "first",
          "losos-backup/uncommitted": "Uncommitted changes in ~/src/notes on desktop",
      }, branches

  with subtest("a second backup sends what changed and removes what went"):
      alice(
          "echo again >> Documents/letter.txt && rm Documents/big.bin && echo 'alias la=ls' >> .bashrc"
          " && cd src/notes && git add -A && git -c user.name=a -c user.email=a@a commit -qm second"
      )
      report = back_up()
      assert report["uploaded"] == 1 and report["deleted"] == 1 and report["unchanged"] == 0, report
      assert "again" in box.succeed(f"cat {files}/Documents/letter.txt")
      box.fail(f"test -e {files}/Documents/big.bin")
      branches = {b["name"]: b["commit"]["message"].strip() for b in forgejo("notes/branches")}
      assert branches == {"main": "second"}, branches
      # One commit more for the changed config, on top of the first.
      assert report["configs_changed"], report
      commits = forgejo("desktop-config/commits")
      assert len(commits) == 2 and commits[0]["parents"][0]["sha"] == commits[1]["sha"], commits
''
