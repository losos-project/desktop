# A host whose machines run under emulation, with the KVM modules kept out,
# so a test does not depend on nested virtualisation the runner may not give.
#
# The test driver gives every VM `clocksource=acpi_pm`, a timer in QEMU:
# each look at the clock leaves the VM. An emulator looks all the time, and a
# machine that boots in a minute on a host with its own clock took a quarter
# of an hour on CI, or longer than its test waits. The last clocksource= on
# the command line counts. Where the VM has no KVM clock, the kernel picks
# its own best one.
{ lib, ... }:

{
  boot.blacklistedKernelModules = [
    "kvm_intel"
    "kvm_amd"
  ];
  boot.kernelParams = lib.mkAfter [ "clocksource=kvm-clock" ];
}
