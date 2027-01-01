# Two states of a Flatpak remote with derisk in it (derisk-files.nix), signed by
# a key made here: `current`, and `old`, where the newest derisk was made before
# the image's.
pkgs:
pkgs.runCommand "flatpak-derisk"
  {
    nativeBuildInputs = with pkgs; [
      flatpak
      gnupg
    ];
  }
  ''
    export HOME=$TMPDIR GNUPGHOME=$TMPDIR/keys
    mkdir -m 700 $GNUPGHOME
    gpg --batch --passphrase "" --quick-gen-key losos@localhost ed25519 sign never
    mkdir -p $out app/files/share/derisk app/export runtime/files runtime/usr
    gpg --armor --export losos@localhost > $out/key.asc

    sign="--gpg-sign=losos@localhost --gpg-homedir=$GNUPGHOME"
    # Into a repository, a folder, as a branch.
    publish() {
      flatpak build-export --disable-sandbox $sign $4 $out/$1 $2 $3
      flatpak build-update-repo $sign $out/$1
    }
    printf '[Runtime]\nname=org.freedesktop.Platform\n' > runtime/metadata
    printf '[Application]\nname=org.derisk.Shell\nruntime=org.freedesktop.Platform/x86_64/26.08\n' \
      > app/metadata
    echo 200 > app/files/share/derisk/built
    publish current runtime 26.08 --runtime
    publish current app stable

    cp -r $out/current $out/old
    echo 50 > app/files/share/derisk/built
    publish old app stable
  ''
