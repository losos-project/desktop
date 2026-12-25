  const downloads = {
    onCreated: Event(),
    onChanged: Event(),
    onErased: Event(),
    onDeterminingFilename: Event(),
    download: remote("downloads.download"),
    search: noop([]),
    cancel: noop(undefined),
    pause: noop(undefined),
    resume: noop(undefined),
    erase: noop([]),
    removeFile: noop(undefined),
    show: noop(undefined),
    showDefaultFolder: () => {},
    open: () => {},
    setShelfEnabled: () => {},
    State: { IN_PROGRESS: "in_progress", INTERRUPTED: "interrupted", COMPLETE: "complete" },
    InterruptReason: {},
  };

  const webNavigation = {
    onBeforeNavigate: Event(),
    onCommitted: Event(),
    onDOMContentLoaded: Event(),
    onCompleted: Event(),
    onErrorOccurred: Event(),
    onCreatedNavigationTarget: Event(),
    onReferenceFragmentUpdated: Event(),
    onTabReplaced: Event(),
    onHistoryStateUpdated: Event(),
    getFrame: remote("webNavigation.getFrame"),
    getAllFrames: remote("webNavigation.getAllFrames"),
  };

  const permissions = {
    onAdded: Event(),
    onRemoved: Event(),
    contains: remote("permissions.contains"),
    request: remote("permissions.request"),
    // Permissions here are the manifest's and are not revoked at run time,
    // so say so rather than report a removal that did not happen.
    remove: api(async () => {
      throw new Error("chrome.permissions.remove is not supported");
    }),
    getAll: remote("permissions.getAll"),
  };

  const offscreen = {
    Reason: {
      TESTING: "TESTING", AUDIO_PLAYBACK: "AUDIO_PLAYBACK", IFRAME_SCRIPTING: "IFRAME_SCRIPTING", DOM_SCRAPING: "DOM_SCRAPING",
      BLOBS: "BLOBS", DOM_PARSER: "DOM_PARSER", USER_MEDIA: "USER_MEDIA", DISPLAY_MEDIA: "DISPLAY_MEDIA", WEB_RTC: "WEB_RTC",
      CLIPBOARD: "CLIPBOARD", LOCAL_STORAGE: "LOCAL_STORAGE", WORKERS: "WORKERS", BATTERY_STATUS: "BATTERY_STATUS",
      MATCH_MEDIA: "MATCH_MEDIA", GEOLOCATION: "GEOLOCATION",
    },
    createDocument: remote("offscreen.createDocument"),
    closeDocument: remote("offscreen.closeDocument"),
    hasDocument: remote("offscreen.hasDocument"),
  };

