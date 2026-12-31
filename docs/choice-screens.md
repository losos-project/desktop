# Active users and the choice screens

Under the EU's Digital Markets Act, an operating system with 45 million
monthly active end users in the EU is a gatekeeper (Art. 3(2)(b)), and a
gatekeeper must show users in the EEA a choice screen for the browser and the
search engine (Art. 6(3)). derisk has both screens and keeps them hidden until
a count of active users turns them on. This page describes that count.

![losos-ping posts a monthly id and the architecture to the proxy's /ping, which adds the id to HyperLogLogs and answers which choice screens are on; the answer goes to policy.conf, and derisk opens Settings, Default apps at login](images/choice-screens.svg)

## What is sent

`nixos/modules/ping.nix` gives every signed-in user a
systemd user timer, `losos-ping`, that runs a few minutes into each session
and then daily. It POSTs two lines to `losos.ping.url`. One is `id`,
the SHA-256 of a random secret in `~/.local/state/losos/ping-secret` and the
current month. The other is `arch`. The id changes every month, so the proxy
can count a person once a month but can't link one month to the next. Nothing
else is sent: no account, no hardware id, no version.

> [!IMPORTANT]
> Counting is off until LosOS asks people first. `losos-ping` sends something
> only when `privacy.count_me = true` is in
> `~/.config/derisk/settings.conf`, and nothing writes that yet. The proxy
> answers what older images still send, but doesn't count it, and it saves
> nothing about it. The front page shows no count in the meantime. The rest of
> this page describes how the count worked.

## What is counted

`proxy/` adds the id to HyperLogLogs, from which no id can be read back:
`actives:<YYYY-MM>` and `actives:<YYYY-MM>:<arch>` for the month, and
`actives:<YYYY-MM-DD>` for the day. Cloudflare, which is in front of every
Render service, names the request's country in the header `cf-ipcountry`. When
that is an EU member state, the proxy also adds the id to
`actives:<YYYY-MM>:eu` and `actives:<YYYY-MM-DD>:eu`. The proxy reads only
that country code, to pick the counts, and never reads or stores the address.
Each count it compares against a threshold is the larger of the current
period's EU count and the previous one's, so a new month or day does not start
from zero.

## What comes back

The answer is
`{"region":"eu","choice_screens":{"browser":…,"search":…}}`. Both screens are
on for a request from the EEA, meaning the EU, Iceland, Liechtenstein and
Norway, once either EU count reaches its threshold. They are off everywhere
else. The script writes the answer to `~/.local/state/derisk/policy.conf`,
which derisk reads. If a screen is on and nothing has been chosen yet, derisk
opens Settings on its Default apps page at login, and the page stays in
Settings afterwards. Both screens list their options in a new random order
each time, with none preselected. The browser screen offers the installed
browsers and installs others from Flathub.

![Settings' Default apps page opened at login: a Browser list and a Search engine list, each in random order with nothing chosen](images/choice-screens-default-apps.png)

## The live count

A `GET` of the same address answers with the totals, `{"month":…,"day":…}`:
how many people pinged this month and today, by UTC, everywhere. Reading it
counts nothing, and it says nothing about the EU's share or any one person.
The [front page](https://losos-project.github.io/desktop/) shows both numbers
when it is built with `LOSOS_PING_URL`, and asks again every ten seconds, but
only while they are on screen, so that the service can sleep the rest of the
time.

## Setting up the count

The proxy runs on [Render](https://render.com), on the free plan, as the
service `losos-desktop-proxy` that `render.yaml` describes, at
`https://losos-desktop-proxy.onrender.com`. Images ping it, and the front page
shows its count, when CI's Actions variable `LOSOS_PING_URL` is
`https://losos-desktop-proxy.onrender.com/ping`. The service sleeps after 15
minutes without a request, and the next answer takes about a minute;
`losos-ping` retries for longer than that.

The proxy holds the counts in memory and saves them in two places. Saving
merges both ways, so a place that lost its data gets it back from the proxy.

- **The cache** is a Render Key Value store, at the address `render.yaml` gives
  the proxy as `REDIS_URL`. The proxy saves to it every minute and when Render
  stops it, and reads the counts back from it when it starts. It is a free
  store, in memory only, that belongs to another project. The proxy puts
  `losos:` before the name of every key and touches no other. The counts take
  at most about 250 KB of it, months for 100 days and days for 3.
- **The database** is a Postgres at [Neon](https://neon.com), the project
  `losos-desktop` in Frankfurt, at the address in `DATABASE_URL`. The proxy
  asks it at most once an hour, and once more when it stops after counting
  someone. The free plan gives a database 400 hours of running a month, and one
  that was asked something runs for five minutes.

The table `counts` that `proxy/schema.sql` creates has a row for each count,
with the number of people and the HyperLogLog. The HyperLogLog is cleared the
first time the database is asked after those 100 or 3 days. The number stays,
so the table is also the history of how many people used LosOS on each day and
in each month:

```sql
select name, people from counts order by name;
```

The proxy signs in as `losos_proxy`, a role that can read, add and change rows
but not delete them. `DATABASE_URL` holds its password, so it is set on the
service in Render and `render.yaml` has only its name. With one of the two
places down, the proxy goes on with the other. With neither, it counts all the
same, and a restart begins at zero.

`PING_KEY` is a long random secret, which Render generates when it creates the
service. The proxy counts each id keyed with it. Without it, the
count takes ids as they are given, and someone who picks them carefully can
make one machine count as very many. Setting or changing the key in the middle
of a month counts that month's people a second time.

`CHOICE_SCREENS_AT` sets the monthly threshold, 45000000 by default.
`CHOICE_SCREENS_DAILY_AT` sets a threshold in daily EU pings by distinct user,
with none by default. `CHOICE_SCREENS=on` or `off` forces both screens either
way, for testing or by choice. The proxy writes both EU counts to the
service's log on Render at every ping. A person's location comes from their
address at the time of the ping, not from a setting on the machine, so a VPN
changes it.
