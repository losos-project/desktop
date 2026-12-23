# Skydive

Skydive is an agent that works in the apps you have open. It looks at the
screen, then clicks, types and scrolls, or draws on the screen to show you how
to do it yourself. Its models run on the computer.

Press **Super+Shift+Space** to open it. A blue frame goes around the screen and
a pill appears at the bottom. Type what you want into the pill and press Enter,
or press **Mic** and say it. The pill tells you what Skydive is doing. Its own
pointer, labelled Skydive, shows where it is working.

- **Act** and **Guide** switch between the two ways to work. In Guide mode it
  can't click or type. It circles things and writes what to do beside them.
- Asking for something else while it works replaces the first request.
- After Enter, the keyboard belongs to your apps again. Click the pill to type
  into it.

## Stopping it

Press **Stop**, press Escape twice, or press Super+Shift+Space again. derisk
then ends the agent's process, even in the middle of a thought, and refuses any
input still on its way from it. Only a real keyboard and mouse count for this,
so the agent can neither press Stop nor prevent it.

## The models

The model that looks at the screen is Qwen3-VL 4B Instruct,
`qwen3-vl:4b-instruct`, 3.3 GB and Apache-2.0. It runs in the same Ollama as
[Ask derisk](assistant.md) and isn't in the image. The first request downloads
it, and the pill shows how far that is.

Of five small models tried on derisk's own apps, it was the best at pressing
the right button. Without a GPU it is slow: a 4-core cloud machine needed
about a minute for each look at the screen. Ollama uses the GPU when there is
one.

Speech goes to Whisper's `base.en` model in
[whisper.cpp](https://github.com/ggml-org/whisper.cpp), which is in the image
and understands English. It starts when you first say something and stops ten
minutes after the last time. The microphone is only on while the button says
**Mic On**.

## Using another server

These options are in `nixos/modules/skydive.nix`:

| Option | What |
| --- | --- |
| `losos.skydive.enable` | Whether the image has what Skydive needs |
| `losos.skydive.inference.model` | The model's name in Ollama |
| `losos.skydive.inference.localUrl` | The model server on this computer |
| `losos.skydive.inference.boxUrl` | A LosOS box to use instead when it answers |
| `losos.skydive.voice.enable` | Whether Whisper runs on this computer |
| `losos.skydive.voice.sttUrl` | Where speech is sent |

Every address has to be on this computer or on the local network. The agent
refuses any other, since a server sees your whole screen. Before a screenshot
leaves derisk, the secrets found in it are [blacked out](screenshots.md).

## Files

| Path | What |
| --- | --- |
| `ollama.service` | Runs the model |
| `skydive-whisper.socket` | Listens on `127.0.0.1:8178` for speech |
| `skydive-whisper-server.service` | whisper.cpp, while it is needed |
