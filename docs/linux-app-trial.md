# Opening Ubuntu's and Fedora's apps in CI

`linux-app-trial.yml` sets [Ubuntu and Fedora](linux-apps.md) up on a runner as
a person does, installs packages in them and opens each app from LosOS's side.
It finds apps that LosOS breaks, and it is the only test that starts the real
systems. [Flathub's apps](app-trial.md) and
[Android's](android-app-trial.md) have workflows of their own.

It runs once a week, and on pull requests that change what the systems are made
of. To open certain apps, start the workflow by hand and name them under `apps`,
such as `ubuntu.gimp fedora.gimp`.

## Which apps

- Those in `tools/app-trial/makers.txt`: packages that people download from the
  app's maker, such as Discord's and Zoom's. A row more is all that another one
  takes.
- The 100 most used apps of each system. `tools/app-trial/packages` takes what
  is an app from Ubuntu's catalogue, and the order from
  [Debian's count](https://popcon.debian.org) of what people use, since neither
  system has one.

## What is done with each

1. The package is downloaded and installed by `ubuntu-app-support install` or
   `fedora-app-support install`, as when a person opens it in Files. The app has
   to be in the app grid after that.
2. The app is opened as the app grid does it. It works if it has a window with
   something drawn in it for twenty seconds in a row, within a minute of its
   start. Nothing is clicked or typed.
3. If it doesn't work, it is opened inside the machine, on a small desktop with
   nothing of LosOS's in between. An app that doesn't open there either is "not
   tested": it may need an account, a device or a graphics card.
4. If it opened there, it is opened as in step 2 once more. An app that fails
   twice is one that LosOS breaks.

The report on the run's page lists them. The artifacts have a picture of every
opening, what the app printed, and the machine's log.

## How it runs

One job builds `tools/app-trial/systems.nix`: the image's app support with its
units, and Sway to show windows on. The others start the system with the
runner's KVM and open about twenty apps in it, one after another. The apps stay
installed until the job ends, as on a PC.

The apps are other people's programs, and run inside the machine. The jobs have
no secrets and a token that can only read. Each job first opens the terminal
that every machine has. If that doesn't open, the job fails and none of its apps
is reported, since the fault is then not theirs.

## Fixing what it finds

Once a day `app-fixes.yml` gives the apps that LosOS breaks to a coding agent,
which opens a pull request for them. This workflow then opens those apps on that
pull request's branch, and a comment there says which ones open now. A person
merges it. [Coding agents in CI](ci-agents.md) says what holds the agent.

## Trying it

With Nix, `cargo` and an account that has systemd's user manager:

```bash
kit=$(nix build --impure --no-link --print-out-paths --expr \
  'import ./tools/app-trial/systems.nix (builtins.getFlake (toString ./.))')
install -D "$(tools/app-trial/build)" ~/.local/bin/app-trial
tools/app-trial/run-system ubuntu "$kit" out \
  "mousepad|org.xfce.mousepad|https://…/mousepad_0.6.5-1_amd64.deb"
```

This sets Ubuntu up for your account if it isn't yet, which takes a few minutes
with KVM and about fifteen without.
