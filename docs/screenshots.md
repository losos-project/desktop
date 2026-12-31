# Screenshots

Print takes a screenshot of the whole screen and saves it in
`Pictures/Screenshots`. Apps take one through the portal, and agents through
derisk's `screenshot` tool. Before any of these pictures is encoded, derisk
blacks out the secrets in it, so they never reach a file, an app or a
language model. This is on by default. Settings, Privacy, Screenshots turns
it off (`privacy.redact_screenshots`), and also for
[the text an agent reads from the screen](agent-protocol.md#computer-use).

## Looking at one

The notification for a Print screenshot has an Open button, which shows the
picture in the Image Viewer. Clicking the notification does the same. Later,
open the file from Files, or open the Image Viewer from the command palette:
without a file it shows the newest screenshot.

Previous and Next, or the arrow keys, go through the folder. Zoom with the
buttons, with `+` and `-`, or with Ctrl and the wheel. `1` is the actual size
and `0` fits the picture in the window. Drag a picture that is larger than the
window to move around in it.

The Image Viewer is the default app for PNG, JPEG, WebP, GIF, SVG, BMP, TIFF,
ICO, Netpbm and QOI files. It only shows them. To change a picture, install an
editor from the Store.

## What is blacked out

| Kind | How it is found |
| --- | --- |
| Passwords | Password fields in the accessibility tree, whatever they show, and the value after a label such as `Password:`, `PIN:` or `passphrase =` |
| Keys and tokens | Their prefixes (GitHub, GitLab, Slack, Stripe, AWS, Google, `sk-`), JSON web tokens, the value after `TOKEN=`, `API key:` or `secret:`, and any run of letters and digits random enough to be one, which covers private keys' bodies |
| Card numbers | 13 to 19 digits that pass the Luhn check, or four groups of four digits however OCR read them |
| IBANs | A country code, check digits and the rest, when the mod 97 check passes |
| Email addresses | Any `name@domain.tld` |
| Phone numbers | `+`, a country code and 8 to 15 digits |
| Onion addresses | Version 3 and version 2 `.onion` names, even with a few characters misread |
| Wallet addresses | Bitcoin bech32 and Ethereum addresses, and Monero and legacy Bitcoin addresses by their randomness |
| IP addresses | Public IPv4 and IPv6 addresses. Private, loopback and link-local ones say nothing about anyone and stay |
| Windows | Password managers' and authenticators' windows, whole: KeePassXC, Bitwarden, 1Password, Proton Pass, Secrets, Passwords and Keys, KWallet Manager, Authenticator |

Words, file names, paths, dates, version numbers, Nix store hashes, UUIDs
and Git commit hashes are left alone.

![A terminal in a screenshot before and after: the email address, card number, IBAN, password, GitHub token, onion address and public IP address are black boxes, and the rest reads as before](images/screenshot-redaction.png)

## How it works

`derisk-redact`, a crate in derisk, does the finding. It works from three
sources.

1. **The screen's text.** [ocrs](https://github.com/robertknight/ocrs), a
   pure-Rust OCR engine, reads every line of the screenshot. Patterns find
   the secrets in each line, and each secret's own characters give the box
   to black out. ocrs looks for words in a picture of 600x800 pixels, so
   derisk searches the screen in pieces of that size: a whole screen made
   that small has no readable small text. Every line is read twice, as it is
   and with light and dark exchanged, because OCR seldom makes the same
   mistake in both. The patterns allow for the usual ones, such as a lost `=`
   or `@`, a space after a dot, or `1` read as `l`.
2. **The accessibility tree's password fields.** derisk asks the
   compositor for the tree in the same frame as the screenshot. Password
   fields are blacked out whatever they show, and so are the windows of the
   apps listed above.
3. **The tree's other text.** Every element's name and value is checked with
   the same patterns. This text needs no reading, so OCR cannot misread it.
   A small element with a secret goes black whole. A large one, such as a
   document, goes black only where OCR found the secret, unless OCR found
   nothing there.

Reading a 1080p screen takes about two seconds, and up to four when it is
full of small text. derisk does it on the thread that encodes the picture, so
the desktop never waits. The notification for
a Print screenshot says what was blacked out, such as "Blacked out 2 emails
and 1 key". An agent's result says it in `redacted`.

## The OCR models

ocrs reads with two models, `text-detection.onnx`, which finds the words,
and `text-recognition.onnx`, which reads each line. Together they are about
12 MB. `nixos/pkgs/derisk.nix` fetches them by hash and installs them in
derisk's `share/derisk/ocr`, where derisk finds them beside its `bin`.
`$DERISK_OCR_MODELS` names another directory, and `derisk/ocr` under
`$XDG_DATA_DIRS` works too. derisk loads them the first time a screenshot needs
them and keeps them.

> [!WARNING]
> Without the models, derisk can only black out what the accessibility tree
> knows about: password fields, password managers and the text of derisk's
> own apps. The notification then says the text could not be read. Check
> such a screenshot before you share it.

## Limits

Redaction finds secrets by their look, so it cannot know everything that is
private. A name, a street address, a face or a password typed into a text
editor with no label beside it stays visible. Text that is very large (60
pixels), rotated or over a busy picture may not be read, and OCR now and then
misreads a line of ordinary text. On 29 test screens with 398 made-up secrets,
12 stayed readable. The boxes cover what was found and
nothing more, so look over a screenshot before you post it anywhere public.

Screen sharing and recording go through xdg-desktop-portal-wlr, not
derisk's screenshot path, and are not redacted.
