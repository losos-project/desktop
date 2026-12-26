# This documentation, the Docusaurus site in website/ with docs/ as its
# pages, built to be read offline (docs/troubleshooting.md, the docs.nix
# module). DOCS_OFFLINE gives it hash routes, so every page loads from one
# index.html opened as a file:// URL with no server, and adds
# sections/<page>/<heading>.html, the plain files derisk's error alerts open
# (website/offline-sections.js).
#
# Only docs/, website/ and the Bun workspace's manifests are its source, so a
# change anywhere else in the repository leaves it as it was. The hash of its
# packages changes with bun.lock: tools/nix-refresh-hashes.
{
  lib,
  stdenvNoCC,
  bun,
  cacert,
  nodejs,
}:

let
  # What Bun installs from: bun.lock names every member of the workspace.
  manifests = lib.fileset.unions [
    ../../package.json
    ../../bun.lock
    ../../bunfig.toml
    ../../proxy/package.json
    ../../website/package.json
  ];

  packages = stdenvNoCC.mkDerivation {
    pname = "losos-docs-packages";
    version = "0";
    src = lib.fileset.toSource {
      root = ../..;
      fileset = manifests;
    };

    # cacert's hook points SSL_CERT_FILE at its certificates, or at
    # NIX_SSL_CERT_FILE when the one who builds has set it.
    nativeBuildInputs = [
      bun
      cacert
    ];
    impureEnvVars = lib.fetchers.proxyImpureEnvVars;

    # No package runs code of its own here (--ignore-scripts).
    buildPhase = ''
      runHook preBuild
      export HOME=$TMPDIR
      bun install --frozen-lockfile --ignore-scripts --no-progress \
        --backend=copyfile --filter losos-desktop-docs
      runHook postBuild
    '';
    installPhase = ''
      runHook preInstall
      mkdir "$out"
      mv node_modules "$out"
      runHook postInstall
    '';
    # A path of the store in here would make the hash depend on nixpkgs.
    dontFixup = true;

    outputHashMode = "recursive";
    outputHash = "sha256-A0rXAAAZ/deSOOE8KuGRY+KlEdFLlU3z4SdM9v85ho0=";
  };
in
stdenvNoCC.mkDerivation {
  pname = "losos-docs";
  version = "0";
  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.unions [
      manifests
      ../../docs
      (lib.fileset.difference ../../website (lib.fileset.maybeMissing ../../website/node_modules))
    ];
  };

  nativeBuildInputs = [ nodejs ];
  env.DOCS_OFFLINE = "1";

  buildPhase = ''
    runHook preBuild
    # Docusaurus keeps a cache under the home directory.
    export HOME=$TMPDIR
    ln -s ${packages}/node_modules node_modules
    cd website
    node ../node_modules/@docusaurus/core/bin/docusaurus.mjs build \
      --out-dir "$out/share/doc/losos"
    runHook postBuild
  '';
  # The build writes the site to the output itself.
  dontInstall = true;

  meta = {
    description = "The LosOS Desktop documentation, for reading offline";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.all;
  };
}
