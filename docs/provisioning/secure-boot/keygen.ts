#!/usr/bin/env bun
// LosOS Desktop Secure Boot key ceremony: generate the signing keypair on YOUR
// machine, outside any git checkout, and optionally upload the private key to
// the `secure-boot` GitHub Environment via `gh secret set`.
import { chmodSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { spawnSync } from "node:child_process";

function usage(): never {
  process.stderr.write(
    "usage: bun docs/provisioning/secure-boot/keygen.ts [DIR] [OPTIONS]\n" +
      "  DIR                  output directory (default: ~/losos-desktop-secure-boot)\n" +
      "  --days N             certificate validity in days (default: 3650)\n" +
      "  --upload             upload private key via gh secret set\n" +
      "  --repo OWNER/REPO    GitHub repo for --upload (default: losos-project/desktop)\n" +
      "  --env NAME           GitHub environment for --upload (default: secure-boot)\n" +
      "  --allow-in-repo      allow writing inside a git checkout (for tests only)\n",
  );
  process.exit(2);
}

function run(cmd: string[], input?: string): string {
  const p = spawnSync(cmd[0], cmd.slice(1), {
    input,
    stdio: [input !== undefined ? "pipe" : "ignore", "pipe", "pipe"],
    encoding: "utf8",
  });
  if (p.error) {
    process.stderr.write(`keygen: failed to run ${cmd[0]}: ${p.error.message}\n`);
    process.exit(1);
  }
  if (p.status !== 0) {
    process.stderr.write(p.stderr || p.stdout || `keygen: ${cmd[0]} exited ${p.status}\n`);
    process.exit(p.status ?? 1);
  }
  return p.stdout ?? "";
}

function insideGitRepo(targetDir: string): boolean {
  let cur = resolve(targetDir);
  while (true) {
    if (existsSync(join(cur, ".git"))) return true;
    const parent = dirname(cur);
    if (parent === cur) return false;
    cur = parent;
  }
}

let dir = join(homedir(), "losos-desktop-secure-boot");
let days = "3650";
let upload = false;
let repo = "losos-project/desktop";
let envName = "secure-boot";
let allowInRepo = false;
let gotDir = false;

const args = process.argv.slice(2);
for (let i = 0; i < args.length; i++) {
  const a = args[i];
  if (a === "-h" || a === "--help") usage();
  else if (a === "--days") days = args[++i] ?? usage();
  else if (a === "--upload") upload = true;
  else if (a === "--repo") repo = args[++i] ?? usage();
  else if (a === "--env") envName = args[++i] ?? usage();
  else if (a === "--allow-in-repo") allowInRepo = true;
  else if (a.startsWith("-")) usage();
  else if (!gotDir) {
    dir = a;
    gotDir = true;
  } else usage();
}

const outDir = resolve(dir);
if (!allowInRepo && insideGitRepo(outDir)) {
  process.stderr.write(
    `keygen: refusing to write private keys inside a git repository (${outDir}); pick a path outside the checkout\n`,
  );
  process.exit(1);
}

const name = "losos-desktop-secure-boot";
const key = resolve(outDir, `${name}.key`);
const crt = resolve(outDir, `${name}.crt`);
const cer = resolve(outDir, `${name}.cer`);

if (existsSync(key) || existsSync(crt) || existsSync(cer)) {
  process.stderr.write(`keygen: ${outDir}/${name}.* already exists; refusing to overwrite an existing key\n`);
  process.exit(1);
}

mkdirSync(outDir, { recursive: true, mode: 0o700 });
run([
  "openssl", "req", "-new", "-x509", "-newkey", "rsa:2048", "-sha256", "-nodes",
  "-days", days, "-subj", "/CN=LosOS Desktop Secure Boot/O=LosOS/",
  "-keyout", key, "-out", crt,
]);
chmodSync(key, 0o600);
chmodSync(crt, 0o644);
run(["openssl", "x509", "-in", crt, "-outform", "DER", "-out", cer]);
chmodSync(cer, 0o644);

const fpLine = run(["openssl", "x509", "-in", crt, "-noout", "-fingerprint", "-sha256"]).trim();
const fp = fpLine.split("=")[1] ?? fpLine;

if (upload) {
  run(["gh", "secret", "set", "SECURE_BOOT_KEY", "--env", envName, "--repo", repo], readFileSync(key, "utf8"));
  process.stdout.write(`keygen: uploaded SECURE_BOOT_KEY to ${repo} (environment: ${envName})\n`);
}

process.stdout.write(`keygen: made ${outDir}/${name}.{key,crt,cer}
        SHA-256 fingerprint: ${fp}

Next steps (docs/provisioning/secure-boot/README.md has the full guide):
${upload ? "" : `  1. Upload the private key to the GitHub environment secret (nowhere else):
       gh secret set SECURE_BOOT_KEY --env ${envName} --repo ${repo} < ${key}
`}  ${upload ? "1" : "2"}. Commit the public certificate at nixos/keys/secure-boot.crt:
       cp ${crt} nixos/keys/secure-boot.crt
  ${upload ? "2" : "3"}. Store ${key} offline. Never commit it or copy it into a repository checkout.
`);
