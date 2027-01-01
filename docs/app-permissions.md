# App permissions

Settings → Privacy turns location, camera and microphone off for every Flatpak
app (it denies them in the portal permission store on Save; turning one back on
lets apps ask again), stops the recently used files list, and empties trash
older than 1 to 365 days. Under it, each installed Flatpak app's network,
display, sound, device, folder and session-bus access can be switched, and so
can [its just-in-time compiler](jit.md); derisk
writes these as `flatpak override --user` does, to
`$XDG_DATA_HOME/flatpak/overrides/<app>`, so they apply the next time the app
starts. Its portal answers (camera, microphone, location, background,
notifications, screenshots) are set to Ask, Allow or Deny through
`flatpak permission-set` (`$DERISK_FLATPAK`, else `flatpak` on `PATH`).

The same page has
[the privacy display](sign-in.md#dimming-and-the-privacy-display), off until you
turn it on. Its settings are `privacy_display.*` in `settings.conf`. Its
**Screenshots** section turns [the redaction of screenshots](screenshots.md)
off, which is `privacy.redact_screenshots`.
