# Enhanced Assistance

Enhanced Assistance is an agent that works in the apps you have open. It looks
at the screen, then clicks, types and scrolls, or draws on the screen to show
you how to do it yourself. Its models run on the computer.

Press **Super+Shift+Space** to open it. A blue frame goes around the screen and
a pill appears at the bottom. Type what you want into the pill and press Enter,
or press **Mic** and say it. The pill tells you what Enhanced Assistance is
doing. Its own pointer, labelled Enhanced Assistance, shows where it is
working.

![Enhanced Assistance over three open windows: the blue frame, its own pointer with its name, and the pill at the bottom with Act, Mic and Stop](images/enhanced-assistance.png)

- **Act** and **Guide** switch between the two ways to work. In Guide mode it
  can't click or type. It circles things and writes what to do beside them.
- Whatever you add while it works is taken into account. It looks at the screen
  again and goes on from there.
- With **Mic** on, your words appear in the pill as you say them. You can keep
  talking while it works. Saying "stop" stops it.
- Drag the pill by its edge to move it. It stays there the next time.
- After Enter, the keyboard belongs to your apps again. Click the pill to type
  into it.

## When you step in

Move the mouse, click or type, and Enhanced Assistance waits. It goes on once
you have done nothing for a second and a half. If the thing it was about to
press is gone or has changed by then, it looks at the screen again instead.

Before it sends a message, buys something or deletes something, it asks in the
pill. **Allow** lets it do that one thing. **Skip** tells it no, and it goes on
another way. It never goes on by itself. What counts is decided from the
button's name, the model's own description of the step and, for keys and typed
text, what has the focus and what was typed before. It also asks before typing
text that goes on after a Tab, since that lands somewhere it hasn't looked. An
app that names its buttons badly can still slip through, so keep an eye on it
when it matters.

## Settings

Under **Settings › Assistant**:

- **Action speed**: Deliberate is slow enough to follow every move, Fast doesn't
  wait at all, and Balanced is in between.
- **Instructions**: what it should always keep to, such as "use Danube for the
  web".
- **Start and stop**: another shortcut, or `none`.
- **Control pill**: puts a pill you moved back at the bottom.

## Stopping it

Press **Stop**, press Escape twice within a second, or press the shortcut
again. derisk
then ends the agent's process, even in the middle of a thought, and refuses any
input still on its way from it. Only a real keyboard and mouse count for this,
so the agent can neither press Stop nor prevent it.

Locking the screen stops Enhanced Assistance too, and its microphone with it.
The shortcut does nothing until you unlock.

## The models

The model that looks at the screen is Qwen3-VL 4B Instruct,
`qwen3-vl:4b-instruct`, 3.3 GB and Apache-2.0. It runs in the same Ollama as
[Ask derisk](assistant.md) and isn't in the image. The first request downloads
it, and the pill shows how far that is. The other accounts on the computer can ask
the same model, but [can't change it or stand in for it](assistant.md#who-can-reach-it).

Of five small models tried on derisk's own apps, it was the best at pressing
the right button. Without a GPU it is slow: a 4-core cloud machine needed about
a minute for each look at the screen. Ollama uses the GPU when there is one. If
the model answers within five seconds, Enhanced Assistance also shows it small
pictures of the last few seconds, so it can follow what moves.

Speech goes to Whisper's `base.en` model in
[whisper.cpp](https://github.com/ggml-org/whisper.cpp), which is in the image
and understands English. It starts when you first say something and stops ten
minutes after the last time. The microphone is only on while the button says
**Mic On**. Every account can have speech written down by it. None can make it
load another model, because its request for that is taken out of the build, and
systemd holds its address whether it runs or not.

## Using another server

These options are in `nixos/modules/enhanced-assistance.nix`:

| Option | What |
| --- | --- |
| `losos.enhancedAssistance.enable` | Whether the image has what Enhanced Assistance needs |
| `losos.enhancedAssistance.inference.model` | The model's name in Ollama |
| `losos.enhancedAssistance.inference.localUrl` | The model server on this computer |
| `losos.enhancedAssistance.inference.boxUrl` | A LosOS box to use instead when it answers, such as `https://losos-box.local/v1` |
| `losos.enhancedAssistance.voice.enable` | Whether Whisper runs on this computer |
| `losos.enhancedAssistance.voice.sttUrl` | Where speech is sent |

Every address has to be on this computer or on the local network. The agent
refuses any other, since a server sees your whole screen.

A server on another computer needs an `https://` address. With plain `http://`
nothing is sent, and the pill says so. Ollama and whisper.cpp only speak HTTP,
so the box needs a web server with a certificate in front of them. If you made
that certificate yourself, add its authority to
`security.pki.certificateFiles`. While the certificate isn't trusted, the box
counts as not answering and Enhanced Assistance uses the model on this
computer. The agent's log says why. If the model server on this computer
doesn't answer, Enhanced Assistance says so and tries no other port.

Before a screenshot leaves derisk, the secrets found in it are
[blacked out](screenshots.md). For a model on another computer, the same secrets
are taken out of the list of what is on the screen. Settings, Privacy,
Screenshots turns both off.

## Files

| Path | What |
| --- | --- |
| `ollama.service` | Runs the model, behind `ollama-front.service` on `127.0.0.1:11434` |
| `enhanced-assistance-whisper.socket` | Listens on `127.0.0.1:8178` for speech |
| `enhanced-assistance-whisper-server.service` | whisper.cpp, while it is needed |
