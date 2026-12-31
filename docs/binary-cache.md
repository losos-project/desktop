# Binary cache

`proxy/` is a small web server. A WebAssembly module compiled from Rust,
`proxy/src/lib.rs`, makes every decision, and the TypeScript around it, run by
node, only fetches. `proxy/wasm/` holds the functions the TypeScript calls. It
answers the daily [ping](choice-screens.md) and serves three things from this
project's GHCR namespace:

- **A Nix binary cache.** `tools/nix-cache-push` pushes each store path as
  one OCI artifact, `nix-cache:<store hash>`, holding its signed narinfo and
  its NAR. The proxy answers `/<hash>.narinfo`, with its `URL:` pointed back
  at the proxy, and redirects `/nar/<hash>/<file>` to GHCR's blob storage, so
  a NAR never passes through it. A real `nix copy` once pulled and verified
  a signed path through it against a fake registry. The automated tests in
  `proxy/test/` run the handler against a fake fetch that answers like the
  registry, with no Nix involved.
  The OCI artifacts do not require a hosted proxy to consume: a client with
  `oras` can pull an individual path directly from GHCR by its store hash,
  and serve the resulting signed narinfo/NAR locally. LosOS's installer uses
  this path, so cache substitution works without deploying `proxy/`.
- **Build caches.** `/build-cache/<name>/<arch>/<part>` still redirects to
  a `losos-ccache:<arch>` artifact if one was pushed earlier. CI no longer
  fills it. Nothing in the overlay compiles through ccache. GTK and Qt
  come from cache.nixos.org.
- **Updates.** `/updates/<channel>/<arch>/<file>` serves a file of
  `images:<channel>-<arch>`, which CI's publish job moves to each release
  that passed verification. With `LOSOS_PROXY_URL` set, CI sets
  `losos.update.baseUrl` to `<proxy>/updates/<channel>/<arch>/`, so
  sysupdate fetches manifests and images through the proxy. The channels
  are the [release cadences](releases.md#release-cadences), `nightly`,
  `weekly`, `monthly` and `yearly`. Without the variable, images update from
  each channel's newest GitHub release instead. They go through an index on
  the documentation site and a service on the machine that joins split
  files, as [Releases](releases.md#updating-from-github-releases) explains.

![CI pushes store paths, releases and compiler caches to GHCR; the proxy redirects Nix, sysupdate and CI to GHCR's storage; each nightly is also a GitHub release](images/binary-cache.svg)

The packages are public, so any machine can run the proxy for itself, without
a token:

```
cd proxy && sh build.sh
GHCR_REPOSITORY=losos-project/desktop node --experimental-strip-types serve.ts 127.0.0.1:8484
```

The Nix cache also has a public address on [Render](https://render.com),
`https://losos-desktop-ghcr-cache.onrender.com`. That is LosOS's
[`tools/ghcr-cache`](https://github.com/dasmatus/losos/tree/main/tools/ghcr-cache),
unchanged, which `render.yaml` at the root of this repository points at this
project's package. It serves store paths only, so updates, `/ping` and the
build caches need `proxy/`, and `LOSOS_PROXY_URL` must not name it.
derisk's CI pushes everything it builds to the same place, its packages and
the crates and dependencies they are compiled from, signed with a key of its
own, `losos-derisk-1`, so they come from this address too. Its `/stats` page
counts what was found and what was missing. The plan is Render's free one:
after 15 minutes without a request the first answer takes about a minute.

Beside GHCR, which has every file, the service uses four stores, as LosOS's
own does. It works without any of them, only slower:

| Store | What it has | Setting |
| ----- | ----------- | ------- |
| Neon project `losos-desktop-cache-paths` | each path somebody asked for, with its narinfo and where its file lies, so that GHCR is asked only once | `LOSOS_GHCR_CACHE_LIST_URL` |
| Neon project `losos-desktop-cache-stats` | the totals of the `/stats` page, written once an hour | `LOSOS_GHCR_CACHE_POSTGRES_URL` |
| Neon project `losos-desktop-cache-nars`, bucket `nars` | copies of the small files asked for most, and every minute a copy of the service's keys in the next store | `LOSOS_GHCR_CACHE_BUCKET_URL` |
| Render's Key Value store that the pings use | the totals and the last hour, for a restart | `LOSOS_GHCR_CACHE_STORE_URL` |

Each has its own project because Neon's free hours and traffic count per
project. The service's keys in the Key Value store begin with
`losos-ghcr-cache:` and the package's name; the store belongs to another
project, and nothing else in it is read or copied. LosOS's service also keeps
itself awake for part of the day. This one does not, because the free hours
are shared.

CI does not ask Render, whose free hours a busy day of jobs would use up. The
CI image has the same program, and `losos-ci-cache` starts it inside the job:
`tools/ci-setup --nix` does so, and the jobs without it do so before they
build. It reads GHCR directly and takes the public keys from `flake.nix`.

`flake.nix` here and in derisk names this address and both public keys in
`nixConfig`. Nix asks whether to use them, and `--accept-flake-config` says
yes. On a machine with a Nix daemon only a user in `trusted-users` can say so;
elsewhere, put the same in `/etc/nix/nix.conf`:

```
substituters = https://cache.nixos.org/ https://losos-desktop-ghcr-cache.onrender.com/   # or http://127.0.0.1:8484/
trusted-public-keys = cache.nixos.org-1:6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY= losos-desktop-1:dyW7JUBM96cVu8Ai3qEe0iubFqvI00IcOqyocI2Row0= losos-derisk-1:4TJVvrpDe+4R4ge+3xBp4sclapqt2p6WO2vPpwkONjs=
```

> [!IMPORTANT]
> Keep cache.nixos.org in the substituter list when adding the project cache.
> Without the optional project cache, Nix's default cache.nixos.org remains
> enabled.

Six things are set up once, outside the repository:

1. **Render.** A Blueprint of `render.yaml` creates both services on the free
   plan, `losos-desktop-ghcr-cache` and `losos-desktop-proxy`, and follows the
   file on `main`. The second is `proxy/`, built with `proxy/Dockerfile`, at
   `https://losos-desktop-proxy.onrender.com`. It hosts the proxy's update,
   ping and build cache routes. All free services of a Render workspace share
   750 hours a month, and a sleeping one uses none. When the hours are used
   up, Render stops all of them until the next month.
   [Setting up the count](choice-screens.md#setting-up-the-count) has the
   cache and the database for the pings. The three Neon addresses of
   `losos-desktop-ghcr-cache` go in its settings in Render, under the names in
   the table above: the databases as `postgresql://…?sslmode=require`, each
   with a login for that database alone, and the bucket as
   `https://key-id:secret@host/nars?region=eu-central-1`.
2. **GHCR.** Make the `desktop/nix-cache`, `desktop/images` and
   `desktop/losos-ccache` packages public once CI has created them.
   Or give the proxy a read-only token as `GHCR_TOKEN`, with its owner's
   GitHub login as `GHCR_USERNAME`.
3. **A signing key.** Run `nix key generate-secret --key-name
   losos-desktop-1` and store the result as the secret
   `NIX_CACHE_SIGNING_KEY`. Store its public half, from `nix key
   convert-secret-to-public`, in `nixConfig` in both repositories'
   `flake.nix`.
4. **`LOSOS_PROXY_URL` (optional).** Set the deployment URL without a
   trailing slash when images should fetch updates from the hosted proxy.
   It is not required to publish or consume Nix cache artifacts: CI reads them
   from GHCR, and appliances can
   pull store-path artifacts directly with `oras`. Flake evaluation reads
   this variable for the optional update URL, so CI passes `--impure` when
   it builds, checks and collects the release. CI uploads signed cache paths
   to GHCR whenever `NIX_CACHE_SIGNING_KEY` is set, whether or not this URL
   is configured. Only a run on main or on a nightly's tag uploads them; a
   pull request's run, or one started by hand on another branch, reads the
   cache and writes nothing.
5. **The update signing key**, which every image trusts and every release
   is signed with. Make it on a machine you trust, with no passphrase,
   because CI signs unattended:

   ```
   export GNUPGHOME=$(mktemp -d)
   mkdir -p nixos/keys
   gpg --batch --pinentry-mode loopback --passphrase '' --quick-gen-key 'LosOS Desktop updates' ed25519 sign never
   gpg --armor --export > nixos/keys/update-signing.asc
   gpg --armor --export-secret-keys   # paste into the secret UPDATE_SIGNING_KEY
   rm -rf "$GNUPGHOME"                # once the secret and an offline copy are saved
   ```

   Commit `nixos/keys/update-signing.asc`, which `losos.update.pubring`
   reads. sysupdate verifies every update against it. Put the key's
   fingerprint, from `gpg --show-keys --with-colons
   nixos/keys/update-signing.asc`, in `UPDATE_SIGNING_FPR` in `ci.yml`. The
   `push` job fails without the secret, or with a secret for a different key,
   instead of publishing a release the images would refuse, and the
   `keys` job fails a pull request whose `UPDATE_SIGNING_FPR` is not the
   key in `nixos/keys/update-signing.asc`. Keep an offline copy of the
   secret half. An image trusts only the keys it shipped with, so if the key
   is lost, every installed machine stops taking updates until it is
   reinstalled. A key that is still at hand can be replaced, as the next
   section says. The [release key](provisioning/release-key/README.md) signs
   the same manifest beside this one and is set up separately.
6. **derisk's builds.** In the settings of the `desktop/nix-cache` package,
   under Manage Actions access, add the repository `derisk` with the role
   Write. In derisk's settings, give the environment `rust-binaries` the
   secret `NIX_CACHE_SIGNING_KEY` with a key named `losos-derisk-1`, made as
   in step 3, and let only `main` deploy to it. Its public half goes in
   `nixConfig` in both repositories' `flake.nix`. Without the secret or the
   access, derisk's CI warns and pushes nothing.

> [!WARNING]
> Before setting `LOSOS_PROXY_URL`, check the public deployment.
> `/nix-cache-info` must return the cache metadata, an absent
> store hash must return 404 rather than `502 token: 403`, and a published
> release's `/updates/<channel>/<arch>/SHA256SUMS` must be readable. A ready
> deployment alone does not prove GHCR access works. The variable also changes
> image's update source, so leave it unset while the registry is
> inaccessible.

## Replacing the update key

A machine checks an update against the keys of the version it is running,
not the one it is installing. So a new key reaches machines inside a
release the old key signed, and only then may it sign one itself:

1. Make the new key as in step 5 above, but write its public half to
   `nixos/keys/update-signing-next.asc`, and keep its secret half offline
   for now. Merge that. `losos.update.pubring` reads both files, so every
   release from then on trusts both keys, and the old key still signs them.
2. Wait until the machines have installed one of those releases. A machine
   takes the newest release of its
   [cadence](releases.md#release-cadences), so each cadence
   has to publish one, the yearly one last.
3. In one pull request, move `update-signing-next.asc` over
   `update-signing.asc` and put the new fingerprint in `UPDATE_SIGNING_FPR`
   in `ci.yml`. Once it merges, put the new secret half in
   `UPDATE_SIGNING_KEY`. A run in between fails at `push`, which compares
   the secret with the fingerprint, and publishes nothing.

> [!WARNING]
> A machine that installed none of the releases from step 1 refuses every
> release after step 3, and only a reinstall from a new
> [installer](installer.md) brings it back. Leave enough time in step 2 for
> the machines that update least often.
