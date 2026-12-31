# Opening Windows' and macOS's apps in CI

`windows-app-trial.yml` and `macos-app-trial.yml` install apps in Windows and
macOS and open each one through LosOS's server inside the system
([App windows](app-windows.md)). They find apps that LosOS breaks. Each runs
once a week, and on pull requests that change its server. To open certain apps,
start the workflow by hand and name them under `apps`, such as
`windows.VideoLAN.VLC` or `macos.firefox`.

They run on GitHub's own Windows and Mac runners and not in LosOS's machines.
macOS may only run on Apple's computers, which those Macs are. They have Intel's
processors, as the macOS that LosOS sets up expects. So the workflows test the
servers and not the machines. `windows-install.yml` sets up
[the Windows machine](windows-apps.md).

## Which apps

- For macOS, the 100 casks that people installed the most in 90 days, by
  Homebrew's own count. Betas, packages without an app and apps for Apple
  silicon alone are left out.
- For Windows, `tools/guest-app-trial/windows.txt`, since winget has no such
  count. A line more is all that another app takes.

LosOS's [Store](store.md) has the apps of both lists.

## What is done with each

1. winget or Homebrew installs the package. LosOS's server then has to list the
   app. A package that asks for an agreement is not installed, as nobody is
   there to give one. On a Mac, the mark that makes macOS ask before a
   downloaded app's first start is removed. The macOS server leaves out apps
   that say they have no place in the Dock, such as Docker, so these count as
   not installed.
2. The app is opened through the server, as LosOS's app grid does it. It works
   if the server sends a window with something drawn in it, within a minute, and
   that window stays for twenty seconds. The trial decodes the video as LosOS
   does. Nothing is clicked or typed.
3. If it doesn't work, the system opens it without the server. An app that has
   no window for twenty seconds there either is "not tested". It may live in the
   menu bar, or need an account or a graphics card.
4. If it had a window there, it is opened as in step 2 once more. An app that
   fails twice is one that LosOS breaks.

The server is started anew each time. Windows that belong to the system, such
as a question of its firewall, don't count.

The report on the run's page lists the apps. The artifacts have the last picture
of every window and what the server printed.

## How it runs

One job builds the server and `tools/guest-app-trial` on the system itself. The
others install and open about eight apps each. At most two Macs and four Windows
runners work at once.

The apps are other people's programs. The jobs that run them have no secrets and
a token that can only read. Each job first opens Notepad or TextEdit. If that
doesn't open, the job fails and none of its apps is reported, since the fault is
then not theirs.

## Fixing what it finds

Once a day `app-fixes.yml` gives each system's broken apps to a coding agent,
which opens a pull request for them. It may change the system's server and not
`src/app-windows/server-core`, which decides who may connect. The workflow then
opens those apps on that pull request's branch, and a comment there says which
ones open now. A person merges it. [Coding agents in CI](ci-agents.md) says what
holds the agent.

## Trying it

In Windows or macOS, with Rust and the system's package manager:

```bash
cargo build --release -p guest-app-trial -p macos-app-server
target/release/guest-app-trial target/release/macos-app-server out firefox
```

It installs the apps and ends their programs afterwards, so use a computer that
has nothing else open. macOS has to allow the server Screen Recording and
Accessibility before.
