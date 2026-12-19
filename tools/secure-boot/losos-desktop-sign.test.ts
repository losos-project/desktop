import { afterAll, describe, expect, test } from "bun:test";
import { chmodSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import {
  findGptEspOffset,
  isLososSignedTarget,
  parseElToritoUefiOffset,
  parseMdirEntries,
  verifyKeyCertMatch,
} from "./sign-lib.ts";

const root = resolve(import.meta.dir, "../..");
const keygen = join(root, "docs/provisioning/secure-boot/keygen.ts");
const cli = join(root, "tools/secure-boot/losos-desktop-sign.ts");
const tmp = mkdtempSync(join(tmpdir(), "losos-sb-test-"));

afterAll(() => {
  rmSync(tmp, { recursive: true, force: true });
});

function makeSyntheticGpt(path: string, espLba: bigint): void {
  const buf = Buffer.alloc(64 * 512);
  // GPT header at LBA 1 (offset 512)
  buf.write("EFI PART", 512, "ascii");
  buf.writeBigUInt64LE(2n, 512 + 72); // partition entries LBA
  buf.writeUInt32LE(4, 512 + 80); // number of entries
  buf.writeUInt32LE(128, 512 + 84); // entry size
  // Partition entry 0 at LBA 2 (offset 1024): EFI System Partition GUID
  const espGuid = Buffer.from([
    0x28, 0x73, 0x2a, 0xc1, 0x1f, 0xf8, 0xd2, 0x11,
    0xba, 0x4b, 0x00, 0xa0, 0xc9, 0x3e, 0xc9, 0x3b,
  ]);
  espGuid.copy(buf, 1024);
  buf.writeBigUInt64LE(espLba, 1024 + 32);
  writeFileSync(path, buf);
}

describe("keygen.ts", () => {
  const dir1 = join(tmp, "ceremony-1");
  const dir2 = join(tmp, "ceremony-2");

  test("generates 0600 key, PEM crt, and DER cer with SHA-256 fingerprint", () => {
    const p = spawnSync("bun", [keygen, dir1, "--days", "30"], { encoding: "utf8" });
    expect(p.status).toBe(0);
    expect(p.stdout).toContain("SHA-256 fingerprint:");
    expect(p.stdout).toContain("gh secret set SECURE_BOOT_KEY --env secure-boot");
    const keyMode = statSync(join(dir1, "losos-desktop-secure-boot.key")).mode & 0o777;
    expect(keyMode).toBe(0o600);
    expect(readFileSync(join(dir1, "losos-desktop-secure-boot.crt"), "utf8")).toContain("BEGIN CERTIFICATE");
    expect(statSync(join(dir1, "losos-desktop-secure-boot.cer")).size).toBeGreaterThan(200);
  });

  test("refuses to overwrite an existing key", () => {
    const p = spawnSync("bun", [keygen, dir1], { encoding: "utf8" });
    expect(p.status).not.toBe(0);
    expect(p.stderr).toContain("refusing to overwrite");
  });

  test("refuses to write inside a git checkout by default", () => {
    const p = spawnSync("bun", [keygen, join(root, "tmp-should-fail")], { encoding: "utf8" });
    expect(p.status).not.toBe(0);
    expect(p.stderr).toContain("inside a git repository");
  });

  test("verifyKeyCertMatch accepts matching pair and rejects mismatched pair", () => {
    const p2 = spawnSync("bun", [keygen, dir2, "--days", "30"], { encoding: "utf8" });
    expect(p2.status).toBe(0);
    const k1 = join(dir1, "losos-desktop-secure-boot.key");
    const c1 = join(dir1, "losos-desktop-secure-boot.crt");
    const c2 = join(dir2, "losos-desktop-secure-boot.crt");
    expect(verifyKeyCertMatch(k1, c1)).toMatch(/^[0-9A-F]{2}(:[0-9A-F]{2}){31}$/);
    expect(() => verifyKeyCertMatch(k1, c2)).toThrow("does not match");
  });
});

describe("sign-lib parsers", () => {
  test("parses UEFI El Torito offset from xorriso report", () => {
    const report = [
      "El Torito catalog  : 149  1",
      "El Torito cat path : /boot.catalog",
      "El Torito images   :   N  Pltf  B   Emul  Ld_seg  Hdpt  Ldsiz         LBA",
      "El Torito boot img :   1  BIOS  y   none  0x0000  0x00      4         150",
      "El Torito boot img :   2  UEFI  y   none  0x0000  0x00  65536        1024",
    ].join("\n");
    expect(parseElToritoUefiOffset(report)).toBe(1024 * 2048);
    expect(() => parseElToritoUefiOffset("no uefi image here")).toThrow("no UEFI El Torito");
  });

  test("finds GPT EFI System Partition byte offset", () => {
    const img = join(tmp, "disk.raw");
    makeSyntheticGpt(img, 2048n);
    expect(findGptEspOffset(img)).toBe(2048 * 512);
    const bad = join(tmp, "not-gpt.raw");
    writeFileSync(bad, Buffer.alloc(4096));
    expect(() => findGptEspOffset(bad)).toThrow("no GPT EFI System Partition");
  });

  test("selects only LosOS-owned EFI targets and skips shim/MokManager/BOOT", () => {
    expect(isLososSignedTarget("BOOTX64.EFI")).toBe(false);
    expect(isLososSignedTarget("shimx64.efi")).toBe(false);
    expect(isLososSignedTarget("mmx64.efi")).toBe(false);
    expect(isLososSignedTarget("grubx64.efi")).toBe(true);
    expect(isLososSignedTarget("grubaa64.efi")).toBe(true);
    expect(isLososSignedTarget("losos-desktop_20261219.120000_x86_64.efi")).toBe(true);

    const out = "::/EFI/BOOT/BOOTX64.EFI\n::/EFI/BOOT/mmx64.efi\n::/EFI/BOOT/grubx64.efi\n";
    expect(parseMdirEntries(out, "/EFI/BOOT")).toEqual(["::/EFI/BOOT/grubx64.efi"]);
  });
});

describe("losos-desktop-sign CLI with stubbed sbsign/sbverify", () => {
  test("sign-uki and verify round-trip cleanly and reject wrong cert", () => {
    const binDir = join(tmp, "stub-bin");
    spawnSync("mkdir", ["-p", binDir]);
    const sbsign = join(binDir, "sbsign");
    const sbverify = join(binDir, "sbverify");
    writeFileSync(
      sbsign,
      `#!/usr/bin/env bash
set -euo pipefail
key="" cert="" out="" in=""
while [ $# -gt 0 ]; do
  case "$1" in
    --key) key="$2"; shift 2 ;;
    --cert) cert="$2"; shift 2 ;;
    --output) out="$2"; shift 2 ;;
    *) in="$1"; shift ;;
  esac
done
fp=$(openssl x509 -in "$cert" -noout -fingerprint -sha256 | cut -d= -f2)
cat "$in" > "$out"
printf "\nSIGNED:%s\n" "$fp" >> "$out"
`,
    );
    writeFileSync(
      sbverify,
      `#!/usr/bin/env bash
set -euo pipefail
cert="" in="" list=0
while [ $# -gt 0 ]; do
  case "$1" in
    --cert) cert="$2"; shift 2 ;;
    --list) list=1; shift ;;
    *) in="$1"; shift ;;
  esac
done
if [ "$list" = 1 ]; then grep "^SIGNED:" "$in" || echo "No signatures"; exit 0; fi
fp=$(openssl x509 -in "$cert" -noout -fingerprint -sha256 | cut -d= -f2)
grep -q "^SIGNED:$fp$" "$in"
`,
    );
    chmodSync(sbsign, 0o755);
    chmodSync(sbverify, 0o755);

    const env = { ...process.env, PATH: `${binDir}:${process.env.PATH}` };
    const k1 = join(tmp, "ceremony-1/losos-desktop-secure-boot.key");
    const c1 = join(tmp, "ceremony-1/losos-desktop-secure-boot.crt");
    const c2 = join(tmp, "ceremony-2/losos-desktop-secure-boot.crt");
    const uki = join(tmp, "test.efi");
    writeFileSync(uki, "MZ_DUMMY_UKI");

    const signed = spawnSync("bun", [cli, "sign-uki", "--key", k1, "--cert", c1, uki], { env, encoding: "utf8" });
    expect(signed.status).toBe(0);
    expect(signed.stdout).toContain("signed UKI");

    const ok = spawnSync("bun", [cli, "verify", "--cert", c1, uki], { env, encoding: "utf8" });
    expect(ok.status).toBe(0);
    expect(ok.stdout).toContain("verified UKI");

    const bad = spawnSync("bun", [cli, "verify", "--cert", c2, uki], { env, encoding: "utf8" });
    expect(bad.status).not.toBe(0);
  });
});
