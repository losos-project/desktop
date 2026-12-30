# Active users and the choice screens

Under the EU's Digital Markets Act, an operating system with 45 million
monthly active end users in the EU is a gatekeeper (Art. 3(2)(b)), and a
gatekeeper must show users in the EEA a choice screen for the browser and the
search engine (Art. 6(3)). derisk has both screens and keeps them hidden until
a count of active users turns them on. This page describes that count.

![losos-ping posts a monthly id and the architecture to the proxy's /ping, which adds the id to HyperLogLogs in Redis and answers which choice screens are on; the answer goes to policy.conf, and derisk opens Settings, Default apps at login](images/choice-screens.svg)

## What is sent

`nixos/modules/ping.nix` gives every signed-in user a
systemd user timer, `losos-ping`, that runs a few minutes into each session
and then daily. It POSTs two lines to `losos.ping.url`. One is `id`,
the SHA-256 of a random secret in `~/.local/state/losos/ping-secret` and the
current month. The other is `arch`. The id changes every month, so the proxy
can count a person once a month but can't link one month to the next. Nothing
else is sent: no account, no hardware id, no version.

> [!TIP]
> Turn it off with **Count me as an active user** on the **Privacy** page in
> Settings, which writes `privacy.usage_ping = false`. A build with neither
> `LOSOS_PING_URL` nor `LOSOS_PROXY_URL`, or with `losos.ping.url = null`, has
> no timer at all.

## What is counted

`proxy/` adds the id to the month's HyperLogLogs in Redis,
`losos:actives:<YYYY-MM>` and `losos:actives:<YYYY-MM>:<arch>`. Cloudflare,
which is in front of every Render service, names the request's country in the
header `cf-ipcountry`. When that is an EU member state, the proxy also adds
the id to `losos:actives:<YYYY-MM>:eu` and to the day's
`losos:actives:<YYYY-MM-DD>:eu`. Month keys are kept for 100 days and day keys
for 3. The proxy reads only that country code, to pick the keys. It never
reads or stores the address, and a HyperLogLog cannot give an id back. Each
count it compares against a threshold is the larger of the current period's EU
count and the previous one's, so a new month or day does not start from zero.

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

## Setting up the count

The proxy runs on [Render](https://render.com), on the free plan, as the
service `losos-desktop-proxy` that `render.yaml` describes, at
`https://losos-desktop-proxy.onrender.com`. Images ping it when CI's Actions
variable `LOSOS_PING_URL` is `https://losos-desktop-proxy.onrender.com/ping`.
The service sleeps after 15 minutes without a request, and the next answer
takes about a minute; `losos-ping` retries for longer than that.

The counts are kept in a Render Key Value store, whose address `render.yaml`
gives the proxy as `REDIS_URL`. The store is a free one that belongs to
another project, so the proxy puts `losos:` before the name of every key and
touches no other. At most, the counts take about 250 KB of it. A free store
keeps its data in memory only: a restart empties it, and when it is full it
drops the keys that were used least recently. Everyone who is still active is
counted again at their next daily ping. The previous month's count, and anyone
who does not come back that month, are lost, so the counts can be too low,
never too high. Without a store, or while it does not answer, the proxy still
answers pings, with both screens off unless `CHOICE_SCREENS` says otherwise,
and counts nothing.

`PING_KEY` is a long random secret, which Render generates when it creates the
service. The proxy counts each id keyed with it. Without it, the
count takes ids as they are given, and someone who picks them carefully can
make one machine count as very many. Setting or changing the key in the middle
of a month counts that month's people a second time.

`CHOICE_SCREENS_AT` sets the monthly threshold, 45000000 by default.
`CHOICE_SCREENS_DAILY_AT` sets a threshold in daily EU pings by distinct user,
with none by default. `CHOICE_SCREENS=on` or `off` forces both screens either
way, for testing or by choice. The proxy writes both EU counts to the
service's log on Render at every ping. The store takes no connection from
outside Render, so the total for everyone, in `losos:actives:<YYYY-MM>`, can
be read only from a service there. A person's location comes from their
address at the time of the ping, not from a setting on the machine, so a VPN
changes it.
