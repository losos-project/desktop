# A host whose machines run under emulation, with the KVM modules kept out,
# so a test does not depend on nested virtualisation the runner may not give.
#
# The test driver gives every VM `clocksource=acpi_pm`, a timer in QEMU:
# each look at the clock leaves the VM. An emulator looks all the time, and a
# machine that boots in a minute on a host with its own clock took a quarter
# of an hour on CI, or longer than its test waits. The last clocksource= on
# the command line counts. Where the VM has no KVM clock, the kernel picks
# its own best one.
#
# An emulator's threads wake each other all the time too, and a processor of
# the VM leaves it to sleep and again to wake. That took half the time on one
# of CI's processors, Xeon 8573C. `haltpoll` looks for work for up to 200 µs
# before it sleeps. Without `force` it wants a host that promises the VM
# processors of its own.
{ lib, ... }:

{
  boot.blacklistedKernelModules = [
    "kvm_intel"
    "kvm_amd"
  ];
  boot.kernelModules = [ "cpuidle_haltpoll" ];
  boot.kernelParams = lib.mkAfter [
    "clocksource=kvm-clock"
    "cpuidle_haltpoll.force=1"
  ];
}
