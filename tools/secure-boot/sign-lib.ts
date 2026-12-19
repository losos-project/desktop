// Shared helpers for losos-desktop-sign: key/cert verification, El Torito
// and GPT ESP offset discovery, FAT target enumeration, and PE signing.
import { openSync, readSync, closeSync, existsSync, readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";

const ESP_GUID = Buffer.from([
  0x28, 0x73, 0x2a, 0xc1, 0x1f, 0xf8, 0xd2, 0x11,
  0xba, 0x4b, 0x00, 0xa0, 0xc9, 0x3e, 0xc9, 0x3b,
]);

export interface RunResult {
  status: number;
  stdout: string;
  stderr: string;
}

export function runTool(cmd: string[], opts: { allowFail?: boolean } = {}): RunResult {
  const p = spawnSync(cmd[0], cmd.slice(1), {
    stdio: ["ignore", "pipe", "pipe"],
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (p.error) {
    throw new Error(`failed to run ${cmd[0]}: ${p.error.message}`);
  }
  const status = p.status ?? 1;
  const stdout = p.stdout ?? "";
  const stderr = p.stderr ?? "";
  if (status !== 0 && !opts.allowFail) {
    const detail = (stderr || stdout).trim();
    throw new Error(`${cmd[0]} failed (exit ${status})${detail ? `: ${detail}` : ""}`);
  }
  return { status, stdout, stderr };
}

export function certFingerprint(certPath: string): string {
  if (!existsSync(certPath)) throw new Error(`certificate not found: ${certPath}`);
  const out = runTool(["openssl", "x509", "-in", certPath, "-noout", "-fingerprint", "-sha256"]).stdout.trim();
  return out.split("=")[1] ?? out;
}

export function verifyKeyCertMatch(keyPath: string, certPath: string): string {
  if (!existsSync(keyPath)) throw new Error(`private key not found: ${keyPath}`);
  if (!existsSync(certPath)) throw new Error(`certificate not found: ${certPath}`);
  const keyPub = runTool(["openssl", "pkey", "-in", keyPath, "-pubout"]).stdout.trim();
  const certPub = runTool(["openssl", "x509", "-in", certPath, "-noout", "-pubkey"]).stdout.trim();
  if (keyPub !== certPub) {
    throw new Error(`private key ${keyPath} does not match certificate ${certPath}`);
  }
  return certFingerprint(certPath);
}

export function parseElToritoUefiOffset(reportText: string): number {
  for (const line of reportText.split("\n")) {
    const parts = line.trim().split(/\s+/);
    if (parts[0] === "El" && parts[3] === "img" && parts[6] === "UEFI") {
      const lba = Number(parts[parts.length - 1]);
      if (Number.isFinite(lba) && lba >= 0) return lba * 2048;
    }
  }
  throw new Error("no UEFI El Torito boot image found");
}

export function findIsoEspOffset(isoPath: string): number {
  const res = runTool(["xorriso", "-indev", isoPath, "-report_el_torito", "plain"], { allowFail: true });
  return parseElToritoUefiOffset(res.stdout + "\n" + res.stderr);
}

export function findGptEspOffset(imagePath: string): number {
  const fd = openSync(imagePath, "r");
  try {
    for (const sectorSize of [512, 4096]) {
      const hdr = Buffer.alloc(sectorSize);
      if (readSync(fd, hdr, 0, sectorSize, sectorSize) < 92) continue;
      if (hdr.subarray(0, 8).toString("ascii") !== "EFI PART") continue;
      const entriesLba = Number(hdr.readBigUInt64LE(72));
      const numEntries = hdr.readUInt32LE(80);
      const entrySize = hdr.readUInt32LE(84);
      if (entrySize < 128 || numEntries === 0 || numEntries > 4096) continue;
      const table = Buffer.alloc(numEntries * entrySize);
      readSync(fd, table, 0, table.length, entriesLba * sectorSize);
      for (let i = 0; i < numEntries; i++) {
        const off = i * entrySize;
        if (table.subarray(off, off + 16).equals(ESP_GUID)) {
          const firstLba = Number(table.readBigUInt64LE(off + 32));
          return firstLba * sectorSize;
        }
      }
    }
  } finally {
    closeSync(fd);
  }
  throw new Error(`no GPT EFI System Partition found in ${imagePath}`);
}

export function isLososSignedTarget(name: string): boolean {
  const lower = name.toLowerCase();
  if (!lower.endsWith(".efi")) return false;
  // Never re-sign Microsoft-signed shim or MokManager binaries.
  if (lower.startsWith("boot") || lower.startsWith("shim") || lower.startsWith("mm")) return false;
  return true;
}

export function parseMdirEntries(mdirOutput: string, dir: string): string[] {
  const out: string[] = [];
  for (const raw of mdirOutput.split("\n")) {
    const line = raw.trim();
    if (!line || line.startsWith("Volume") || line.startsWith("Directory") || line.includes("files")) continue;
    const base = line.replace(/^::\//, "").replace(/^\/+/, "");
    const leaf = base.split("/").pop() ?? "";
    if (isLososSignedTarget(leaf)) out.push(`::${dir}/${leaf}`);
  }
  return out;
}

export function discoverFatTargets(imageSpec: string): string[] {
  const targets: string[] = [];
  const dirs = ["/EFI/BOOT", "/EFI/losos", "/EFI/Linux"];
  for (const dir of dirs) {
    const res = runTool(["mdir", "-b", "-i", imageSpec, `::${dir}`], { allowFail: true });
    if (res.status !== 0) continue;
    for (const entry of parseMdirEntries(res.stdout, dir)) {
      if (!targets.includes(entry)) targets.push(entry);
    }
  }
  if (targets.length === 0) {
    throw new Error(`no signable LosOS EFI targets found in ${imageSpec}`);
  }
  return targets;
}

export function signPeFile(inputPath: string, outputPath: string, keyPath: string, certPath: string): void {
  runTool(["sbsign", "--key", keyPath, "--cert", certPath, "--output", outputPath, inputPath]);
  runTool(["sbverify", "--cert", certPath, outputPath]);
}

export function verifyPeFile(pePath: string, certPath: string): void {
  runTool(["sbverify", "--cert", certPath, pePath]);
}

export function signFatTargets(
  imageSpec: string,
  keyPath: string,
  certPath: string,
  tmpDir: string,
): string[] {
  const targets = discoverFatTargets(imageSpec);
  for (let i = 0; i < targets.length; i++) {
    const target = targets[i];
    const u = `${tmpDir}/u-${i}.efi`;
    const s = `${tmpDir}/s-${i}.efi`;
    const b = `${tmpDir}/b-${i}.efi`;
    runTool(["mcopy", "-i", imageSpec, target, u]);
    signPeFile(u, s, keyPath, certPath);
    runTool(["mcopy", "-o", "-i", imageSpec, s, target]);
    runTool(["mcopy", "-i", imageSpec, target, b]);
    if (!readFileSync(s).equals(readFileSync(b))) {
      throw new Error(`readback mismatch after writing signed ${target}`);
    }
  }
  return targets;
}

export function verifyFatTargets(imageSpec: string, certPath: string, tmpDir: string): string[] {
  const targets = discoverFatTargets(imageSpec);
  for (let i = 0; i < targets.length; i++) {
    const p = `${tmpDir}/v-${i}.efi`;
    runTool(["mcopy", "-i", imageSpec, targets[i], p]);
    verifyPeFile(p, certPath);
  }
  return targets;
}

export function showFatTargets(imageSpec: string, tmpDir: string): { target: string; info: string }[] {
  const targets = discoverFatTargets(imageSpec);
  return targets.map((target, i) => {
    const p = `${tmpDir}/show-${i}.efi`;
    runTool(["mcopy", "-i", imageSpec, target, p]);
    const res = runTool(["sbverify", "--list", p], { allowFail: true });
    return { target, info: (res.stdout + res.stderr).trim() };
  });
}
