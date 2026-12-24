# The system calls an app's machine may make of the host, as a seccomp
# profile for Podman (losos-app-machine.nix). It holds for libkrun, which is
# what an app that breaks out of its machine becomes, and for passt.
#
# It is Podman's own, less what starts containers, mounts folders, reads
# another process or opens a file by its number. Neither of the two needs
# those, and the kernel has had most of its holes in them. New threads and
# processes stay, new namespaces do not. glibc makes a thread with clone
# where clone3 is missing, which has its flags where no filter can read them.
{
  runCommand,
  jq,
  podman,
}:

runCommand "app-machine-system-calls.json" { nativeBuildInputs = [ jq ]; } ''
  jq --exit-status '
    ["chroot", "clone", "clone3", "fsconfig", "fsmount", "fsopen", "fspick",
     "keyctl", "memfd_secret", "mount", "mount_setattr", "move_mount",
     "name_to_handle_at", "open_tree", "pidfd_getfd", "pivot_root",
     "process_vm_readv", "process_vm_writev", "ptrace", "setns", "umount",
     "umount2", "unshare"] as $refused
    # Every CLONE_NEW… flag that clone takes.
    | 2114060288 as $namespaces
    | if any(.syscalls[]; .action == "SCMP_ACT_ALLOW" and any(.names[]; . == "clone"))
      then . else error("the profile of Podman has changed: look at it again") end
    | .syscalls |= (map(.names -= $refused | select(.names != [])) + [{
        names: ["clone"], action: "SCMP_ACT_ALLOW",
        args: [{index: 0, value: $namespaces, valueTwo: 0, op: "SCMP_CMP_MASKED_EQ"}],
        comment: "", includes: {}, excludes: {}
      }])
  ' ${podman.src}/vendor/go.podman.io/common/pkg/seccomp/seccomp.json > $out
''
