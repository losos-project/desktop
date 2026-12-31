# Testing Android apps

`.github/workflows/android-app-trial.yml` installs Android apps in the virtual
Pixel and opens them, as LosOS does, to say in [the Store](store.md) which
work.

## What it does

1. `tools/android-app-trial/build` builds two programs on the runner:
   `losos-catalogues`, which the Store installs apps with, and
   `android-app-trial`.
2. `android-app-trial plan` picks the most downloaded apps, half from F-Droid
   and half from IzzyOnDroid, by the numbers both publish. It divides them
   among up to five jobs at a time.
3. Each job sets up a Pixel with the image's own
   [`android-app-support`](android-apps.md) and opens its apps one after the
   other, each in its own window. It keeps a picture of each.
   A job in which no app opens fails, and the results of a failed job are
   left out, since the fault is then not the apps'.
4. The last job puts the results together: `report.md` for people, and
   `apps.json` for the Store. On main,
   [`app-results.yml`](app-trial.md#what-the-store-shows) then publishes it.

An app works if it shows a window with something in it for five seconds, within
a minute of being opened. The start screen, on which Android shows the app's
icon, doesn't count. Something means that at least one pixel in a thousand
differs from the most common colour, not counting the window's edges. Otherwise
it has problems:

| Reason | What happened |
| --- | --- |
| doesn't install | Android refused the file |
| shows no window | no window came within the minute |
| shows an empty window | the window stayed one colour, or the app hides it |
| closes by itself | the app ended, or Android said that it keeps stopping |

An app that has nothing to open, such as an add-on, counts as not tested. So
does one whose download failed, and one under which the emulator itself
crashed twice. A result is for the version that was opened, and a newer
version is "Not tested yet" again.

"Works" says only that much. Nobody signs in to an app or uses it. An app that
hides its window from screen recordings, as banks' often do, shows an empty
window here and on LosOS alike, since the window is a recording of the Pixel's
display.

Google Play and AppGallery are not asked for apps in bulk. Only the apps named
in the workflow come from them.

## What a coding agent gets

`android-app-trial cause RESULTS.JSON OUT TRIED...` picks the way in which the
most apps fail, without the ones in `TRIED`, for
[the agent](ci-agents.md) that proposes repairs. The ways are `crash`,
`exception`, `ended`, `empty-window`, `no-window` and `not-installed`, from the
result and what the phone logged. `OUT` then has the way's name, up to twenty
of its apps, and their logs.

It leaves out what LosOS cannot repair: windows that the app hides, apps from
Google Play and AppGallery, which check where they run, and apps so old that
Android refuses them.

## Running it

It runs every week with 100 apps, on a pull request that changes it with four,
and by hand with as many as you ask for:

```bash
gh workflow run android-app-trial.yml -f count=100
gh workflow run android-app-trial.yml -f apps='fdroid/org.videolan.vlc izzy/app.comaps'
```

The results of the apps that a run doesn't open stay as they were.

The apps are other people's programs. They run inside the Pixel, and the jobs
that run them have no secret.
