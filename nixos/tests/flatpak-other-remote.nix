# A Flatpak remote with a runtime and four apps, two of them under the IDs of
# derisk's, signed by a key made here (flatpak-losos.nix).
pkgs:
pkgs.runCommand "flatpak-other"
  {
    nativeBuildInputs = with pkgs; [
      flatpak
      gnupg
    ];
  }
  ''
    export HOME=$TMPDIR GNUPGHOME=$TMPDIR/keys
    mkdir -m 700 $GNUPGHOME
    gpg --batch --passphrase "" --quick-gen-key other@localhost rsa3072 sign never
    mkdir $out
    export_one() {
      mkdir -p $1/files $1/usr $1/export
      printf '%s\n' "$3" > $1/metadata
      flatpak build-export --disable-sandbox --gpg-sign=other@localhost \
        --gpg-homedir=$GNUPGHOME $4 $out/repo $1 $2
    }
    export_one runtime 26.08 "[Runtime]
    name=org.freedesktop.Platform" --runtime
    for id in org.derisk.calculator org.derisk.windows org.example.hello org.example.shipped; do
      export_one $id stable "[Application]
    name=$id
    runtime=org.freedesktop.Platform/x86_64/26.08"
    done
    flatpak build-update-repo --gpg-sign=other@localhost --gpg-homedir=$GNUPGHOME $out/repo
    gpg --export other@localhost > $out/key.gpg
  ''
