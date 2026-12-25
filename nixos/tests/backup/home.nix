# What the backup test backs up (../backup.nix): alice's home, with files,
# configs, links, a cache and two repositories.
''
  with subtest("a home with files, configs, a cache and a repository"):
      alice(
          "mkdir -p Documents .cache/thumbs .config/git src/notes && echo hello > Documents/letter.txt"
          " && echo 'alias ll=ls' > .bashrc && printf '[user]\\n\\tname = Alice\\n' > .config/git/config"
          " && head -c 150M /dev/urandom > Documents/big.bin && echo cache > .cache/thumbs/x"
          " && cd src/notes && git init -q -b main && echo one > a.txt && git add a.txt"
          " && git -c user.name=a -c user.email=a@a commit -qm first && echo draft > draft.txt"
      )
      # Links, one of them a config, as Home Manager writes them.
      alice("ln -s letter.txt Documents/latest && ln -s ../.bashrc .config/bashrc")
      # A repository using Git LFS: a pointer committed, its object in
      # the local store as git-lfs leaves it.
      alice(
          "mkdir -p src/media && cd src/media && git init -q -b main && head -c 3M /dev/urandom > /tmp/blob"
          " && oid=$(sha256sum /tmp/blob | cut -d' ' -f1) && mkdir -p .git/lfs/objects/$(echo $oid | cut -c1-2)/$(echo $oid | cut -c3-4)"
          " && mv /tmp/blob .git/lfs/objects/$(echo $oid | cut -c1-2)/$(echo $oid | cut -c3-4)/$oid"
          " && printf 'version https://git-lfs.github.com/spec/v1\\noid sha256:%s\\nsize %s\\n' $oid $((3 << 20)) > video.bin"
          " && echo 'video.bin filter=lfs diff=lfs merge=lfs -text' > .gitattributes && git add -A"
          " && git -c user.name=a -c user.email=a@a commit -qm video"
      )
      lfs_oid = alice("ls src/media/.git/lfs/objects/*/*/").strip()
''
