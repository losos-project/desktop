# What installer-boot.nix's UEFI half does differently: with a TPM, the
# installer offers a PIN at startup, and encrypts root with it.
{
  # The installer's backend, and the command line its service starts it with.
  backend,
  ExecStart,
  # Its cryptsetup, which only the backend has in its PATH.
  luks,
}:

let
  # The install's last step on its own, `losos-installer encrypt`, with the
  # root definitions and losos-swap the backend was given and the PIN on
  # stdin: installer-boot.nix's install asks for no PIN, so it never gets
  # that far. The recovery key is what it prints.
  encrypt = disk: pin: ''
    set -- ${ExecStart}
    while [ $# -gt 0 ]; do
      case $1 in
        --root-definitions) definitions=$2 ;;
        --swap) swap=$2 ;;
      esac
      shift
    done
    printf '%s\n' '${pin}' \
      | ${backend} encrypt --root-definitions "$definitions" --swap "$swap" --work /run/losos-encrypt ${disk} \
      2> /tmp/encrypt.log
  '';
in
{
  testScript = ''
    import json
    import re

    with subtest("a PC with a TPM is offered a PIN at startup"):
        machine.succeed("test -e /dev/tpmrm0")
        machine.succeed("grep -q '\"encryption\":true' /tmp/install.log")

    with subtest("root, /home and swap are made, root encrypted with the PIN"):
        # As the step before leaves Flathub's catalogue.
        machine.succeed("mkdir -p /run/losos-encrypt/flathub/whole")
        machine.succeed("echo apps > /run/losos-encrypt/flathub/whole/catalogue")
        key = machine.succeed(${builtins.toJSON (encrypt "/dev/vdb" "246813")}).strip()
        print(machine.succeed("cat /tmp/encrypt.log"))
        assert re.fullmatch(r"([cbdefghijklnrtuv]{8}-){7}[cbdefghijklnrtuv]{8}", key), key
        # Neither the PIN nor the key in what the installer logs.
        machine.fail(f"grep -q -e 246813 -e {key} /tmp/encrypt.log")
        root = machine.succeed("blkid -t TYPE=crypto_LUKS -o device /dev/vdb*").strip()
        machine.succeed("blkid -t TYPE=swap -o device /dev/vdb* | grep -q .")
        machine.succeed("lsblk -no PARTTYPENAME /dev/vdb | grep -qi 'linux home'")
        # The raw header, since the text luksDump prints leaves out a token's
        # PIN when cryptsetup cannot find systemd's token plugins.
        dump = machine.succeed(f"${luks} luksDump --dump-json-metadata {root}")
        print(dump)
        tokens = list(json.loads(dump)["tokens"].values())
        tpm = [token for token in tokens if token["type"] == "systemd-tpm2"]
        assert len(tpm) == 1, "repart's slot without a PIN is still there"
        assert tpm[0].get("tpm2-pin") is True, dump
        assert any(token["type"] == "systemd-recovery" for token in tokens), dump

    cryptsetup = "/run/current-system/systemd/lib/systemd/systemd-cryptsetup"

    with subtest("the TPM unlocks root with the PIN and not without it"):
        machine.fail(f"PIN=000000 {cryptsetup} attach probe {root} - tpm2-device=auto,headless=true")
        machine.fail(f"{cryptsetup} attach probe {root} - tpm2-device=auto,headless=true")
        machine.succeed(f"PIN=246813 {cryptsetup} attach probe {root} - tpm2-device=auto,headless=true")
        machine.succeed("blkid -o value -s TYPE /dev/mapper/probe | grep -qx ext4")
        machine.succeed("mkdir -p /mnt/root && mount -o ro /dev/mapper/probe /mnt/root")
        machine.succeed("grep -qx apps /mnt/root/var/lib/flatpak/catalogue")
        machine.succeed("umount /mnt/root")
        machine.succeed(f"{cryptsetup} detach probe")

    with subtest("the recovery key opens root too"):
        machine.succeed(f"printf %s {key} | ${luks} open --test-passphrase {root} --key-file=-")
  '';
}
