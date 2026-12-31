# Kvantum's style plugin, which draws Qt Widgets in derisk's theme
# (docs/themes.md). nixpkgs' package comes with two programs, thirty themes and
# KDE's window library, which brings QML's 190 MB along. The plugin alone
# needs no more of Qt than Papirus already brings into the image.
{ lib, qt6Packages }:

(qt6Packages.qtstyleplugin-kvantum.override { kwindowsystem = null; }).overrideAttrs (old: {
  pname = "losos-kvantum";
  # Qt's tools make the programs' translations.
  nativeBuildInputs = lib.remove qt6Packages.qttools old.nativeBuildInputs;
  buildInputs = lib.subtractLists [
    null
    qt6Packages.qtwayland
  ] old.buildInputs;
  postPatch = old.postPatch + ''
    sed -i '/add_subdirectory(kvantum/d; /add_subdirectory(themes)/d' CMakeLists.txt
  '';
  cmakeFlags = old.cmakeFlags ++ [ (lib.cmakeBool "WITHOUT_KF" true) ];
})
