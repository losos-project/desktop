# Pings

A LosOS Desktop can send one ping a day, so that the project knows roughly how
many are in use. It sends none until the person using it turns that on. A ping
says "a LosOS Desktop is here" and nothing else.

> [!TIP]
> Turn it on with **Count this computer** on the **Privacy** page in Settings,
> which writes `privacy.ping = true` to `~/.config/derisk/settings.conf`.
> Turning it off deletes the tokens that are left.

A build with neither `LOSOS_PING_URL` nor `LOSOS_PROXY_URL`, or without
`losos.ping.publicKey`, has no timer at all.

## What is sent

`nixos/modules/ping.nix` has every signed-in user's systemd user manager run
`losos-ping` (`src/losos-ping`) at irregular times, three to six hours apart. A
run does one of these, or nothing:

- **It gets tokens** when three or fewer are left: `POST /ping/tokens` with
  eight random numbers. The answer is their eight signatures, which become a
  token for each of the next eight days.
- **It pings** when it has a token for today: `POST /ping` with the body `PING`
  and the token in the `authorization` header. The answer is `PONG`, and the
  token is deleted.

Both go over HTTPS alone. There is no account, ID, version, architecture or
country in them. The `user-agent` header is `LosOS Desktop` for everyone.

## What a token hides

The tokens are blind RSA signatures as in
[RFC 9474](https://www.rfc-editor.org/rfc/rfc9474.html), from the crate
`blind-rsa-signatures`. The computer multiplies the token by a secret random
number before the service signs it, and divides that out of the signature. The
service therefore signs something that says nothing about the token. When the
token comes back, the service can check that the signature is its own, but not
when it signed it or for whom. Two tokens of one computer have nothing in
common either.

- The day is inside the token, so each token holds for one day and a computer
  has one for each day.
- The service's public key is in the image, as `nixos/keys/ping.pem`. A service
  that signed for one computer with another key, to recognise it later, would
  be noticed: the computer checks every signature and throws the batch away.
- Eight tokens are always asked for, so their number doesn't say how many days
  a computer was off.

A token can't show that a ping came from a real LosOS Desktop. The program that
asks for tokens is public, so anyone can write another one that does. Proving
it would take something that identifies the computer.

## What the service keeps

`proxy/` counts a ping by the SHA-256 of its token's signature, in two
HyperLogLogs: `pings:<YYYY-MM>` and `pings:<YYYY-MM-DD>`. No hash can be read
back from them, and a token sent twice counts once. The service reads no
address and no country, and writes nothing to its log for a ping.

A `GET` of `/ping` answers with the totals, `{"month":…,"day":…}`, by UTC. The
[front page](https://losos-project.github.io/desktop/) shows both numbers when
it is built with `LOSOS_PING_URL`. It asks again every ten seconds, but only
while they are on screen, so that the service can sleep the rest of the time.

The numbers are pings, not people. A computer that is on every day adds about
30 to a month, and two people who both turned it on add two on one computer.

## What the network still sees

Every connection has an IP address, and the tokens don't change that. Render,
which runs the service, and Cloudflare, which is in front of it, see the
address that asks for tokens and the one that pings. They don't see the
contents of other traffic, but they can tell that this address talked to the
service, and when. Hiding the address from them too would need a relay in
between, such as Tor.

## Older systems

Images from before 31 December 2026 pinged for everyone unless it was turned
off. They sent an ID that changed every month and the architecture. The service
answers those pings with `{}`, and neither reads nor counts them. A system
stops sending them with its next update. `losos-ping` then deletes the secret
the ID was made from, and ignores the switch of that time, which was on from
the start.

## Setting up the service

The proxy runs on [Render](https://render.com), on the free plan, as the
service `losos-desktop-proxy` that `render.yaml` describes, at
`https://losos-desktop-proxy.onrender.com`. Images know where to ping, and the
front page shows the count, when CI's Actions variable `LOSOS_PING_URL` is
`https://losos-desktop-proxy.onrender.com/ping`. The service sleeps after 15
minutes without a request, and the next answer takes about a minute.

The tokens are signed with an RSA key of 2048 bits, which the proxy makes at
the first token anyone asks for and keeps in the database. Nobody has to handle
it. Its public half is what `/ping/key` answers, and goes into the image as
`nixos/keys/ping.pem`:

```sh
curl https://losos-desktop-proxy.onrender.com/ping/key
```

A service with another key can't count images with this one, and the other way
round. Whoever has the private key can make up pings, but learns nothing about
anyone.

The proxy holds the counts in memory and saves them in two places. Saving
merges both ways, so a place that lost its data gets it back from the proxy.

- **The cache** is a Render Key Value store, at the address `render.yaml` gives
  the proxy as `REDIS_URL`. The proxy saves to it every minute and when Render
  stops it, and reads the counts back from it when it starts. It is a free
  store, in memory only, that belongs to another project. The proxy puts
  `losos:` before the name of every key and touches no other. The counts take
  at most about 60 KB of it, months for 100 days and days for 3.
- **The database** is a Postgres at [Neon](https://neon.com), the project
  `losos-desktop` in Frankfurt, at the address in `DATABASE_URL`. The proxy
  asks it at most once an hour, and once more when it stops after counting
  something. The free plan gives a database 400 hours of running a month, and
  one that was asked something runs for five minutes.

The table `counts` that `proxy/schema.sql` creates has a row for each count,
with the number, in the column `people`, and the HyperLogLog. The HyperLogLog is
cleared the first time the database is asked after those 100 or 3 days. The
number stays, so the table is also the history of the pings on each day and in
each month:

```sql
select name, people from counts where name like 'pings:%' order by name;
```

The rows `actives:…` are the count from before, of people by month, day,
architecture and EU membership. Nothing is added to them any more.

The table `keys` has the key for the tokens. The proxy reads it at the first
token or ping after a start, not at every start, so that the database can rest.

The proxy signs in as `losos_proxy`, a role that can read, add and change counts
but not delete them, and can read and add a key. `DATABASE_URL` holds its
password, so it is set on the service in Render, and `render.yaml` has only its
name. With the cache down, the proxy goes on with the database. With the
database down, it counts with the key it has read, and signs and counts nothing
if it has just started.
