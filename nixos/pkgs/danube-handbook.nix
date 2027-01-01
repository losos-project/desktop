# The handbook as the Danube machine's disc carries it
# (modules/danube-machine-cd.nix): the offline site, the entry that opens it
# there (guest/losos-handbook.sh), and which site it is.
{
  losos-docs,
  makeDesktopItem,
  runCommand,
}:

let
  entry = makeDesktopItem {
    name = "losos-handbook";
    desktopName = "Handbook";
    # Its first page, past the one for people who do not have the OS yet.
    exec = "danube file:///usr/local/share/doc/losos-handbook/site/sections/index.html";
  };
in
runCommand "danube-handbook" { } ''
  mkdir $out
  cp -r ${losos-docs}/share/doc/losos $out/site
  cp ${entry}/share/applications/losos-handbook.desktop $out/
  echo ${baseNameOf losos-docs} > $out/version
''
