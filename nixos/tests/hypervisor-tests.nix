# The desktop as a host of machines (hypervisor.nix), for flake.nix's checks.
{ pkgs, common }:

let
  run = import ./run.nix { inherit pkgs common; };
in
{
  # losos-machine makes a machine from the guest template, which boots, lists
  # its apps and sends an app's window to the host over vsock (machines.nix).
  machines = run ./machines.nix;
  # A red machine reaches the host's DHCP and DNS and the internet and
  # nothing else, and the others only their own label's machines and
  # the LosOS boxes machine (machine-labels.nix).
  machine-labels = run ./machine-labels.nix;
  # Opening the Agent starts the person's own machine, whose window reaches the
  # host from its address, whose home is its own encrypted disk, kept across
  # starts, and whose tools channel their session answers (agent.nix).
  agent-machine = run ./agent-machine.nix;
  # LosOS inside virt-manager, on the addresses libvirt has there.
  nested-network = run ./nested-network.nix;
}
