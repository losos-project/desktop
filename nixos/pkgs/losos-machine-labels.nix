# Keeps the machines on their network apart by their colour
# label: a machine's unit runs it when it starts or stops, and it
# puts the machine's ports into an nftables table that filters on the
# bridge (modules/machine-labels.nix, docs/hypervisor.md, "Labels on the
# network").
#
# Built from src/losos-machine-labels, in the workspace (workspace.nix).
{
  lib,
  losos-workspace,
  makeWrapper,
  nftables,
  iproute2,
  util-linux,
}:

losos-workspace.member {
  pname = "losos-machine-labels";
  version = "0.1.0";

  # It is run with a bare environment, so what it runs is on a
  # PATH of its own: nft for the table and ip for the bridge's addresses.
  nativeBuildInputs = [ makeWrapper ];
  postInstall = ''
    wrapProgram $out/bin/losos-machine-labels --prefix PATH : ${
      lib.makeBinPath [
        nftables
        iproute2
        util-linux
      ]
    }
  '';

  doCheck = true;

  meta = {
    description = "Keeps machines apart on the network by their colour label";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-machine-labels";
  };
}
