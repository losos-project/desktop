# App permissions

Settings → Privacy turns location, camera and microphone off for every Flatpak
app (it denies them in the portal permission store on Save; turning one back on
lets apps ask again), stops the recently used files list, and empties trash
older than 1 to 365 days. Each of these is folded under its name, which says how
it stands at the right edge.

**Flatpak apps** lists what is installed. An app's network, sound, device and
folder access can be switched; derisk writes these as `flatpak override --user`
does, to `$XDG_DATA_HOME/flatpak/overrides/<app>`, so they apply the next time
the app starts. Its answers for the camera, the microphone and the location are
set to Ask, Allow or Deny through `flatpak permission-set` (`$DERISK_FLATPAK`,
else `flatpak` on `PATH`).

![The Privacy page of Settings with Flatpak apps unfolded. The LosOS app is chosen, with switches for its network, sound and devices](images/app-permissions.png)

An app gets everything else it asks for, such as the display, Bluetooth and
printing. `flatpak override --user` changes those, and so it does
[the just-in-time compiler](jit.md). **Changed by you** opens to **Reset to app
defaults**, which takes back all of it, and the portals ask again.

The same page has
[the privacy display](sign-in.md#dimming-and-the-privacy-display), off until you
turn it on. Its settings are `privacy_display.*` in `settings.conf`. Its
**Screenshots** section turns [the redaction of screenshots](screenshots.md)
off, which is `privacy.redact_screenshots`.
