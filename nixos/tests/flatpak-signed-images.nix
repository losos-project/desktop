# The files of a Flatpak remote made of images: the list as one host has it,
# and the images and signatures as another does (flatpak-registry.nix). One
# image is signed for the address it has, the other for the list's. A program
# for the test's machine, as Flatpak makes images in /var/tmp, which a build
# of Nix does not have.
pkgs:
pkgs.writeShellApplication {
  name = "make-signed-images";
  runtimeInputs = with pkgs; [
    flatpak
    gnupg
    jq
    skopeo
  ];
  text = ''
    out=$1
    HOME=$(mktemp -d)
    export HOME GNUPGHOME=$HOME/keys
    cd "$HOME"
    mkdir -m 700 "$GNUPGHOME"
    gpg --batch --passphrase "" --quick-gen-key images@localhost rsa3072 sign never
    fingerprint=$(gpg --list-keys --with-colons images@localhost | awk -F: '/^fpr/ { print $10; exit }')
    mkdir -p "$out"/list/index "$out"/images/v2
    gpg --export images@localhost > "$out/key.gpg"

    add() {
      local id=$1 signed_for=$2/example/$1 name=example/$1 digest made config blob files
      mkdir -p "$id/files" "$id/usr"
      printf '[Runtime]\nname=%s\n' "$id" > "$id/metadata"
      flatpak build-export --disable-sandbox --runtime repo "$id" stable
      flatpak build-bundle --oci --runtime repo "$id.image" "$id" stable
      digest=$(jq -r '.manifests[0].digest' "$id.image/index.json")
      made=$id.image/blobs/sha256/''${digest#sha256:}

      files=$out/images/v2/$name
      mkdir -p "$files/manifests" "$files/blobs"
      cp "$made" "$files/manifests/$digest"
      for blob in "$id.image"/blobs/sha256/*; do
        cp "$blob" "$files/blobs/sha256:''${blob##*/}"
      done
      files=$out/list/signatures/$name@''${digest/:/=}
      mkdir -p "$files"
      skopeo standalone-sign "$made" "$signed_for" "$fingerprint" --output "$files/signature-1"

      config=$(jq -r .config.digest "$made")
      jq --arg name "$name" --arg digest "$digest" '{
        Name: $name, Lists: [], Images: [{
          Tags: ["latest"], Digest: $digest,
          MediaType: "application/vnd.oci.image.manifest.v1+json",
          OS: .os, Architecture: .architecture, Annotations: {}, Labels: .config.Labels
        }]
      }' "$id.image/blobs/sha256/''${config#sha256:}" > "$id.json"
    }
    add org.example.right images.test
    add org.example.wrong list.test
    jq --slurp '{ Registry: "http://images.test/", Results: . }' ./*.json > "$out/list/index/static"
  '';
}
