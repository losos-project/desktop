# A judge for the design

`design-review.yml` lets a coding agent use LosOS Desktop as a new owner would,
and rate it. Start it by hand from the Actions tab.

On Sundays it starts by itself with another question: which of our own
[design rules](design-rules.md) does the desktop keep? To ask that by hand, choose
`rules` under `ask`. The two are runs of their own, because an agent that knows
our rules would rate the design by them.

The agent gets a virtual PC with the newest image that CI built on `main`. It
goes through the first setup, uses the apps, and makes mistakes on purpose. Its
tool `desk` has a mouse and a keyboard, and answers with a picture of the
screen. It is told what `desk.md` in `tools/agent/design-review/` says, and the
question: `brief.md` or `rules.md`. It gets no copy of this repository, so with
`brief` it doesn't know what the desktop is meant to be, and with neither which
faults are known.

It takes up to six hours. The verdict is in the run's summary. For `brief` that
is a rating from 1 to 10 for each part, what is wrong with the worst first, and
what to change. For `rules` it is a table with each rule as kept, broken or not
seen. The artifact `design-review` has a picture for every step.

## Reading the verdict

- It is the opinion of one or a few models after some hours. Look at the pictures
  it names before you change something.
- It can't see motion, hear sound or feel how fast a click is answered. The PC
  stands still while the model thinks.
- The virtual PC has no graphics card, battery, Wi-Fi or TPM, and it can't run
  LosOS's own virtual machines at their usual speed.

## The agent

It is [OpenCode](ci-agents.md) with those of its free models that can see. None
is by Anthropic, whose Claude wrote much of this project. Each has a usage limit
of its own. When one stops, the next goes on with the same review, and they go
round until none gets on with it.

When all of them refuse from the start, the judge is Qwen4-35B-A3B, an open
model by Alibaba's Qwen team. It runs on the CI computer itself, without a
graphics card, so it has no usage limit, and takes about a minute for a picture.
`model` in the artifact names the model that finished, and `worked` those that
got only part of the way.

Its container is the one that every agent in CI has: no key, no internet, and
nothing to reach but the models. The one thing more is a socket. What comes
through it can press keys, move the mouse and hand in the verdict, so an app or
a web page that talks the agent into something reaches no further than the
virtual PC.

## At a desk

You need QEMU, ImageMagick, Python and Docker, a release's disk image, and
OVMF's firmware. This starts the PC and the agent's tool, without an agent:

```bash
export FIRMWARE=$(nix build --no-link --print-out-paths nixpkgs#OVMF.fd)/FV
tools/agent/design-review/computer losos-desktop_x86_64.raw /tmp/pc &
python3 tools/agent/design-review/desk.py /tmp/pc/qmp /tmp/socket /tmp/steps &
curl --unix-socket /tmp/socket -d 'key super' -o screen.jpg http://desk/
```
