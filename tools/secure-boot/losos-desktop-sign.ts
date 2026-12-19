#!/usr/bin/env bun
// losos-desktop-sign: post-build Secure Boot signing, verification, and
// inspection for LosOS Desktop UKIs (.efi), installer ISOs (.iso), and disk
// images (.raw). Keeps the private key out of Nix builds and the Nix store.
import { copyFileSync, chmodSync, mkdtempSync, renameSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, extname, join } from "node:path";
import {
  findGptEspOffset,
  findIsoEspOffset,
  runTool,
  showFatTargets,
  signFatTargets,
  signPeFile,
  verifyFatTargets,
  verifyKeyCertMatch,
  verifyPeFile,
} from "./sign-lib.ts";

type TargetKind = "uki" | "iso" | "image";

function usage(): never {
  process.stderr.write(
    "usage: losos-desktop-sign sign-uki   --key KEY --cert CERT [--out OUT] FILE.efi\n" +
      "       losos-desktop-sign sign-iso   --key KEY --cert CERT [--out OUT] FILE.iso\n" +
      "       losos-desktop-sign sign-image --key KEY --cert CERT [--out OUT] FILE.raw\n" +
      "       losos-desktop-sign verify     --cert CERT [--type uki|iso|image] FILE\n" +
      "       losos-desktop-sign show       [--type uki|iso|image] FILE\n",
  );
  process.exit(2);
}

function inferKind(filePath: string, explicit: string): TargetKind {
  if (explicit === "uki" || explicit === "iso" || explicit === "image") return explicit;
  if (explicit) usage();
  const ext = extname(filePath).toLowerCase();
  if (ext === ".efi") return "uki";
  if (ext === ".iso") return "iso";
  if (ext === ".raw" || ext === ".img") return "image";
  throw new Error(`cannot infer target type from extension "${ext}"; pass --type uki|iso|image`);
}

function prepareOutput(inputPath: string, outPath: string): string {
  if (!outPath) return inputPath;
  copyFileSync(inputPath, outPath);
  chmodSync(outPath, statSync(outPath).mode | 0o200);
  return outPath;
}

function fatSpecFor(kind: "iso" | "image", filePath: string): string {
  const offset = kind === "iso" ? findIsoEspOffset(filePath) : findGptEspOffset(filePath);
  return `${filePath}@@${offset}`;
}

function main(): void {
  const cmd = process.argv[2];
  if (!cmd || cmd === "-h" || cmd === "--help") usage();
  const rest = process.argv.slice(3);
  let key = "";
  let cert = "";
  let out = "";
  let typeArg = "";
  let file = "";

  for (let i = 0; i < rest.length; i++) {
    const a = rest[i];
    if (a === "--key") key = rest[++i] ?? "";
    else if (a === "--cert") cert = rest[++i] ?? "";
    else if (a === "--out") out = rest[++i] ?? "";
    else if (a === "--type") typeArg = rest[++i] ?? "";
    else if (a.startsWith("-")) usage();
    else {
      if (file) usage();
      file = a;
    }
  }
  if (!file) usage();

  const tmp = mkdtempSync(join(tmpdir(), "losos-desktop-sign-"));
  try {
    if (cmd === "sign-uki") {
      if (!key || !cert) usage();
      const fp = verifyKeyCertMatch(key, cert);
      const dest = out || file;
      const staged = join(dirname(dest), `.losos-sign-${process.pid}.tmp`);
      try {
        signPeFile(file, staged, key, cert);
        renameSync(staged, dest);
      } finally {
        rmSync(staged, { force: true });
      }
      console.log(`losos-desktop-sign: signed UKI ${dest} (SHA-256 ${fp})`);
    } else if (cmd === "sign-iso" || cmd === "sign-image") {
      if (!key || !cert) usage();
      const fp = verifyKeyCertMatch(key, cert);
      const kind = cmd === "sign-iso" ? "iso" : "image";
      const targetFile = prepareOutput(file, out);
      const signed = signFatTargets(fatSpecFor(kind, targetFile), key, cert, tmp);
      console.log(
        `losos-desktop-sign: signed ${signed.length} target(s) in ${targetFile} (${signed.join(", ")}; SHA-256 ${fp})`,
      );
    } else if (cmd === "verify") {
      if (!cert) usage();
      const kind = inferKind(file, typeArg);
      if (kind === "uki") {
        verifyPeFile(file, cert);
        console.log(`losos-desktop-sign: verified UKI ${file}`);
      } else {
        const verified = verifyFatTargets(fatSpecFor(kind, file), cert, tmp);
        console.log(`losos-desktop-sign: verified ${verified.length} target(s) in ${file} (${verified.join(", ")})`);
      }
    } else if (cmd === "show") {
      const kind = inferKind(file, typeArg);
      if (kind === "uki") {
        const res = runTool(["sbverify", "--list", file], { allowFail: true });
        process.stdout.write(res.stdout + res.stderr);
      } else {
        for (const item of showFatTargets(fatSpecFor(kind, file), tmp)) {
          console.log(`=== ${item.target} ===\n${item.info}`);
        }
      }
    } else {
      usage();
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

try {
  main();
} catch (err) {
  const msg = err instanceof Error ? err.message : String(err);
  process.stderr.write(`losos-desktop-sign: ${msg}\n`);
  process.exit(1);
}
