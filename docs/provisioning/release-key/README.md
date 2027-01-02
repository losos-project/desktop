# Release key ceremony

Every release's `SHA256SUMS` carries two signatures: the
[update key's](../../binary-cache.md) GPG signature, which systemd-sysupdate
checks, and an Ed25519 signature by the release key. An installed system, the
installer ISO and the Windows installer carry the release key's public half
and refuse a release it did not sign. So whoever gets hold of one of the two
keys still cannot make a machine install what they put on GitHub. Somebody
with both would also need GitHub's
[attestation](../../releases.md#what-a-pc-checks) of a release in this
repository. LosOS signs
its own releases the same way, with a key of its own.

The public half is `nixos/keys/release-signing.pem`. An image built without
that file checks releases against the GPG key alone.

The private key is made on your own computer, never in CI. It leaves that
computer only for your two backups and for the secret CI signs with.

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

3. Check in **Settings → Environments → `secure-boot`** that **Deployment
   branches and tags** admits only `main` and `nightly-*`, the tags the
   slower cadences are built from. Without that
   [limit](../secure-boot/README.md#setting-up-the-secure-boot-github-environment)
   any branch's workflow could read the key. Then give CI the private half:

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

A file split into parts is joined first: `cat <file>.part-* > <file>`.

A [release disk](../../installer.md#installing-without-a-network) needs the
file too, as `SHA256SUMS.sig`. Leave it off for an installer from before the
key, which refuses a file it does not know.

## What it does not cover

- An image built with `LOSOS_PROXY_URL` reads the proxy without
  `losos-update-source` in between, so its updates are checked against the
  GPG key alone. So is an install from its ISO, unless the files come from
  GHCR or a release disk.
- CI holds both keys in the same job. The second one helps when one key leaks
  by itself, not when that job is taken over.
- A signature does not expire. Whoever controls the index can go on offering
  an old release that was signed properly. An installed system never goes back
  to an older version by itself, and
  [says so](../../releases.md#knowing-that-a-release-is-the-newest) when it has
  not heard for a week, signed with this key, that it has the newest. A new
  install takes what it is offered, and notices the same way.

## Replacing the key

A machine checks an update with the keys of the version it is running, so a
new key reaches it inside a release the old one signed:

1. Make the new key in a folder of its own,
   `~/losos-desktop-release-key-2`. The commands above would write over the
   old one in the old folder. Copy it to two places as before, and leave
   `LOSOS_RELEASE_KEY` alone. Commit the public half as
   `nixos/keys/release-signing-next.pem`. Every nightly from then on trusts
   both keys, and the old one still signs.
2. Once such a nightly is published, release it for the slower cadences too.
   Otherwise a yearly machine gets it on 1 January:

   ```sh
   for cadence in weekly monthly yearly; do
     gh workflow run ci.yml --repo losos-project/desktop --ref nightly-<YYYYMMDD>T<HHMM> -f cadence=$cadence
   done
   ```

   Wait until the machines have installed one of these releases and restarted
   into it. One that misses them all refuses every release the new key signs.
3. Move `release-signing-next.pem` over `release-signing.pem`. As soon as
   that merges, put the new private half in `LOSOS_RELEASE_KEY`. A nightly in
   between fails and publishes nothing, and the next one goes out.
4. Keep the old private key until every cadence has published a release the
   new one signed.

To replace the [update key](../../binary-cache.md#replacing-the-update-key)
as well, do both at once: both `-next` files in one pull request, both moves
in another, then both secrets. Two replacements in a row lose the machines
that miss either one.

A machine that missed the replacement can catch up while some cadence's newest
release is still one from step 2: pick that cadence in Settings, System,
update, restart and switch back. After that only a new installer helps.

## If the key is lost

- **Only the secret:** set it again from a copy.
- **Only the copies:** CI can still sign. Replace the key now, as above.
- **Both:** nothing can sign the release that would bring a successor. Make a
  new key, set the secret and commit the public half over
  `release-signing.pem`. Every machine that carries the old key then refuses
  updates until it is reinstalled from a new installer.

Never delete `release-signing.pem`. CI would publish without the signature and
stay green, and every machine that carries the key would refuse the release.

## If the key leaks

Replace it as above, but wait days in step 2, not months. Do not delete
`LOSOS_RELEASE_KEY` first: the old key has to sign the releases that carry the
new one. After step 3, start the slower cadences by hand again, on the first
nightly built from the commit that merged step 3 or a later one. A machine trusts the leaked key until it runs a
release without it, and until then the GPG signature protects it.

If the key may have leaked from CI, replace the update key with it, since the
same job reads both. Look through the releases for files that CI did not
attach.
