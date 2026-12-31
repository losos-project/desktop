# A judge for the design

`design-review.yml` lets a coding agent use LosOS Desktop as a new owner would,
and rate it. Start it by hand from the Actions tab.

The agent gets a virtual PC with the newest image that CI built on `main`. It
goes through the first setup, uses the apps, and makes mistakes on purpose. Its
tool `desk` has a mouse and a keyboard, and answers with a picture of the
screen. `tools/agent/design-review/brief.md` is all it is told. It gets no copy
of this repository, so it doesn't know what the desktop is meant to be, or
which faults are known.

It takes up to two hours. The verdict is in the run's summary: a rating from 1
to 10 for each part, what is wrong with the worst first, and what to change. The
artifact `design-review` has a picture for every step.

## Reading the verdict

- It is one model's opinion after an hour or two. Look at the pictures it names
  before you change something.
- It can't see motion, hear sound or feel how fast a click is answered. The
  mouse pointer isn't in its pictures either.
- The virtual PC has no graphics card, battery, Wi-Fi or TPM.

## The agent

It is [OpenCode](ci-agents.md) with those of its free models that can see. They
are made neither by Anthropic nor for this project, whose code Claude wrote much
of. Its container is the one that every agent in CI has: no key, no internet and
no other computer. The one thing more is a socket. What comes through it can
press keys, move the mouse and hand in the verdict, so an app or a web page that
talks the agent into something reaches no further than the virtual PC.

## At a desk

You need QEMU, ImageMagick, Python and Docker, a release's disk image, and
OVMF's firmware. This starts the PC and the agent's tool, without an agent:

```bash
export FIRMWARE=$(nix build --no-link --print-out-paths nixpkgs#OVMF.fd)/FV
tools/agent/design-review/computer losos-desktop_x86_64.raw /tmp/pc &
python3 tools/agent/design-review/desk.py /tmp/pc/qmp /tmp/socket /tmp/steps &
curl --unix-socket /tmp/socket -d 'key super' -o screen.jpg http://desk/
```
