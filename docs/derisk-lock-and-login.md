# Locking and logging in

This page is about derisk's half: the screens, and what the session does.
[Signing in](sign-in.md) covers the PAM stacks, security keys and fingerprints
that LosOS sets up behind them.

## The lock screen

![The lock screen: the time, the date, the user's name, a password field and a button that switches to another user](images/lock-screen.png)

Locking hides every window and sends every key to a field that answers PAM (the
`derisk` service, `crates/derisk/data/pam.d/derisk`) through a `derisk auth`
child process speaking greetd's protocol, so it asks for whatever the stack
wants: the password, a security key's PIN and touch (systemd-homed's FIDO2
unlock), a verification code. When `/etc/pam.d/derisk-fingerprint` is installed,
a second conversation listens to the fingerprint reader beside the field, and
whichever PAM accepts first unlocks. An expired password still unlocks a running
session, with a reminder; the next login asks for a new one. With `--execute`
the session also locks when logind asks it to (`loginctl lock-session`,
`lock-sessions`, `busctl wait` on the session's `Lock` signal) and sets logind's
`LockedHint`. While locked every agent request, `tree`, `screenshot` and `input`
included, gets `"the session is locked"`, and the AT-SPI tree is empty and
ignores actions, since window titles would show through the lock. Enhanced
Assistance ends when the screen locks, and its microphone with it, and its
shortcut opens nothing until it is unlocked.

Behind it is the picture Settings › Wallpaper names for the lock screen, or the
default wallpaper without one. The logo in the corner shows only while both the
desktop and the lock screen have the default wallpaper.

## When nobody uses the computer

With `--execute` the session dims the screen, locks it and suspends after the
minutes Settings › Power sets, and locks before the machine sleeps. It learns
when nobody is using it from swayidle, which it runs for the purpose and which
tells it rather than acting itself (`ext_idle_notifier_v1`); swayidle also keeps
logind's idle hint. A playing video or anything else holding
`zwp_idle_inhibit_v1` on a visible window keeps all of that from happening, and
the top bar says an app is keeping the screen on. A logind lock against sleeping
(`systemd-inhibit --what=sleep`, `--mode=block-weak` to leave the person's own
Suspend working) puts off only the suspend, until it is let go; the screen still
dims and locks. Coming back to a session with Switch user never suspends the
computer for the time that session was out of sight.

## Other screen lockers

swaylock or any `ext_session_lock_v1` locker can lock the session; derisk sets
logind's `LockedHint` for it and does not lock again underneath.

## The polkit dialog

![The polkit dialog over Settings. It says that authentication is required to add or change an account and asks for Ada's password](images/polkit-dialog.png)

With `--execute` the session registers as polkit's authentication agent for its
logind session, so run0, system-wide app installs and fingerprint enrolment can
ask someone to authenticate. Each request dims the desktop under a dialog that
relays what PAM's `polkit-1` stack asks through `polkit-agent-helper-1`'s socket
(`/run/polkit/agent-helper.socket`): the fingerprint reader, a password or
security key PIN, a code. Every key goes to the dialog while it is open, and
input from agents can cancel it but not authenticate. It registers again when
polkitd restarts.

## The display manager

`derisk display-manager` replaces gdm: run as root from a system service, it
starts `derisk greeter` (the lock screen as a login screen) on a VT as an
unprivileged user, checks the password it is given with PAM
(`crates/derisk/data/pam.d/derisk-login`), and then opens the user's PAM
session, so pam_systemd registers it with logind and pam_systemd_home unlocks a
homed home area, and runs the session command as the user. An expired password
is changed in the same conversation before the session starts, and the account's
homed record is brought up to the system's password age
(`/etc/derisk/sign-in.conf`, `password.max_age_days` and `password.warn_days`),
which first-boot setup also creates accounts under. When the session ends the
greeter comes back. The root half draws nothing; the greeter talks to it over
greetd's protocol on a socket only the greeter user can open, so
`derisk greeter` also runs unchanged under greetd. The greeter and the session
each drive the display themselves, through DRM/KMS, libinput and logind,
whenever there is no Wayland or X11 session to nest in (`MCSAPI_BACKEND=kms` or
`=winit` decides instead):

```console
# derisk display-manager --vt 1 -- \
    derisk greeter -- derisk session --execute
```

On LosOS the display manager, the greeter, the session and its lock screen start
[from derisk's Flatpak](derisk-from-flatpak.md) where that works.

It needs a `derisk-greeter` system user and the two PAM services in
`crates/derisk/data/pam.d`.

`/run/derisk-dm/on-screen` holds the PID of the process that keeps the login
screen, once that connected, or of the session last started. The service is
ready before the first login screen, so a health check that wants to know
whether anyone can log in reads that file.

Paths on this page are in
[derisk's repository](https://github.com/losos-project/derisk).
