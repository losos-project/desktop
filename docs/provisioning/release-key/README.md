# Release key ceremony

Every release's `SHA256SUMS` carries two signatures: the
[update key's](../../binary-cache.md) GPG signature, which systemd-sysupdate
checks, and an Ed25519 signature by the release key. An installed system, the
installer ISO and the Windows installer carry the release key's public half
and refuse a release it did not sign. So whoever gets hold of one of the two
keys still cannot make a machine install what they put on GitHub. LosOS signs
its own releases the same way, with a key of its own.

Until there is a key, `nixos/keys/release-signing.pem` does not exist and
releases are checked against the GPG key alone.

The private key is made on your own computer, never in CI. It leaves that
computer once, into the secret CI signs with.

## Make the key, once

Needs OpenSSL 3 and `gh`.

1. Make the key and its public half:

   ```sh
   umask 077
   mkdir ~/losos-desktop-release-key && cd ~/losos-desktop-release-key
   openssl genpkey -algorithm ed25519 -out losos-desktop-release.key
   openssl pkey -in losos-desktop-release.key -pubout -out losos-desktop-release.pem
   ```

2. Copy `losos-desktop-release.key` to two places that are not this computer,
   such as a password manager and a USB stick in a drawer. Do this before the
   next step.

3. Give CI the private half, as a secret of the `secure-boot` environment
   that holds the Secure Boot key.
   [That key's guide](../secure-boot/README.md#setting-up-the-secure-boot-github-environment)
   limits the environment to `main` and release tags:

   ```sh
   gh secret set LOSOS_RELEASE_KEY --env secure-boot --repo losos-project/desktop < losos-desktop-release.key
   ```

4. Copy `losos-desktop-release.pem` to `nixos/keys/release-signing.pem` and
   open a pull request. The secret has to be there first: once the public half
   is merged, `ci.yml` fails a release it cannot sign instead of publishing it
   without the signature.

The next nightly is the first release with both signatures. A system
installed before it does not know the key. It updates to that release on the
GPG signature, as before, and checks both from then on.

A weekly, monthly or yearly release gets the signature once it is made from
such a nightly. Until then, a system that has the key and is switched to that
cadence refuses its newest release, which is older than what it runs anyway.

## What is signed

The signature is over `SHA256SUMS`, which names every file with its version.
It is 64 raw bytes, `SHA256SUMS.sig` in GHCR and `SHA256SUMS-x86_64.sig` on
the GitHub release. To check one by hand:

```sh
openssl pkeyutl -verify -pubin -inkey nixos/keys/release-signing.pem -rawin \
  -in SHA256SUMS-x86_64 -sigfile SHA256SUMS-x86_64.sig
sha256sum --check --ignore-missing SHA256SUMS-x86_64
```

A [release disk](../../installer.md#installing-without-a-network) needs the
file too, as `SHA256SUMS.sig`.

An image built with `LOSOS_PROXY_URL` reads the proxy without
`losos-update-source` in between, so its updates are checked against the GPG
key alone.

## Replacing the key

As with the [update key](../../binary-cache.md#replacing-the-update-key), a
new key reaches machines inside a release the old one signed:

1. Make the new key and commit its public half as
   `nixos/keys/release-signing-next.pem`. Every release from then on trusts
   both, and the old key still signs.
2. Wait until the machines have installed one of those releases.
3. Move `release-signing-next.pem` over `release-signing.pem`, and once that
   merges, put the new private half in `LOSOS_RELEASE_KEY`.

## If the key is lost or leaked

A lost key cannot sign the release that would bring its successor. Every
machine that carries it then refuses updates until it is reinstalled from a
new installer, which is why the key is copied to two places when it is made.

After a leak, replace the key as above. The GPG signature still protects
updates in the meantime. Look through the releases for files that CI did not
attach.
