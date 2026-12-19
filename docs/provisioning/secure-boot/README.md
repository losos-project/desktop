# Secure Boot signing key ceremony

Release UKIs, installer ISOs, and disk images are signed **after** `nix build`
by `losos-desktop-sign` inside CI's `secure-boot` GitHub Environment. The
private key never enters a Nix build, the Nix store, or a git checkout.

## Generating the key (once)

Requires `openssl` and Bun (plus `gh` if using `--upload`). Run on your own
machine, outside the repository:

```sh
bun docs/provisioning/secure-boot/keygen.ts ~/losos-desktop-secure-boot
```

Pass `--upload` to push the private key straight to the `secure-boot`
environment secret without pasting it through a clipboard:

```sh
bun docs/provisioning/secure-boot/keygen.ts ~/losos-desktop-secure-boot --upload
```

Files created (existing files are never overwritten):

| File | Purpose | Where it goes |
| --- | --- | --- |
| `losos-desktop-secure-boot.key` | RSA-2048 private key (mode `0600`) | Offline backup + `SECURE_BOOT_KEY` in `secure-boot` env |
| `losos-desktop-secure-boot.crt` | Self-signed PEM certificate (10 years) | Committed as `nixos/keys/secure-boot.crt` |
| `losos-desktop-secure-boot.cer` | Same certificate in DER | MokManager / firmware enrollment dialogs |

## Setting up the `secure-boot` GitHub Environment

1. In `losos-project/desktop` → **Settings → Environments**, create an
   environment named `secure-boot`.
2. Under **Deployment branches and tags**, restrict it to `main` and release
   tags so pull requests and forks never receive the secret.
3. Upload the private key:
   ```sh
   gh secret set SECURE_BOOT_KEY --env secure-boot --repo losos-project/desktop \
     < ~/losos-desktop-secure-boot/losos-desktop-secure-boot.key
   ```
4. Copy `losos-desktop-secure-boot.crt` to `nixos/keys/secure-boot.crt` and
   open a pull request.
