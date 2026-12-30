# What stands in for a system of Apple's in the tests (program.c): the folder
# that app support keeps one in, with a program of our own as its first.
{
  pkgs,
  device ? "iPhone14,7",
}:

let
  cc = pkgs.pkgsCross.aarch64-multiplatform.stdenv.cc;
  python = pkgs.python3.withPackages (packages: [ packages.pillow ]);
in
pkgs.runCommand "apple-systems-test-program"
  {
    nativeBuildInputs = [
      cc
      python
    ];
    hardeningDisable = [ "all" ];
  }
  ''
    cp ${./program.c} program.c
    cp ${./darwin.h} darwin.h
    python3 ${./words.py} words.h
    # x18 is Darwin's own, and there is no library to call into.
    ${cc.targetPrefix}cc -O2 -Wall -Wextra -Werror -ffreestanding -nostdlib -fPIC \
      -fvisibility=hidden -mgeneral-regs-only -mno-outline-atomics -ffixed-x18 \
      -fno-tree-loop-distribute-patterns -c program.c
    ${cc.targetPrefix}ld -T ${./program.ld} program.o -o program.elf
    ${cc.targetPrefix}objcopy -O binary program.elf program
    mkdir $out
    python3 ${./root.py} program $out/root ${device}
  ''
