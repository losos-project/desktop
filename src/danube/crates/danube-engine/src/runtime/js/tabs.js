  // --- Tabs and windows ------------------------------------------------

  const tabs = {
    TAB_ID_NONE: -1,
    onCreated: Event(),
    onUpdated: Event(),
    onActivated: Event(),
    onRemoved: Event(),
    onReplaced: Event(),
    onMoved: Event(),
    onAttached: Event(),
    onDetached: Event(),
    onHighlighted: Event(),
    onZoomChange: Event(),
    query: remote("tabs.query"),
    get: remote("tabs.get"),
    getCurrent: api(() => call("tabs.getCurrent")),
    create: remote("tabs.create"),
    update: api((...a) => (a.length === 1 ? call("tabs.update", null, a[0]) : call("tabs.update", a[0], a[1]))),
    remove: remote("tabs.remove"),
    reload: remote("tabs.reload"),
    goBack: remote("tabs.goBack"),
    goForward: remote("tabs.goForward"),
    highlight: noop({ id: 1 }),
    move: noop(undefined),
    getZoom: noop(1),
    setZoom: noop(undefined),
    detectLanguage: noop(config.lang),
    captureVisibleTab: api(async () => {
      throw new Error("tabs.captureVisibleTab is not available in Danube");
    }),
    sendMessage: api((tabId, message, options) => call("tabs.sendMessage", tabId, message === undefined ? null : message, options || null)),
    connect: (tabId, info) => {
      const name = (info && info.name) || "";
      const frameId = info && info.frameId !== undefined ? info.frameId : null;
      return makePort(name, undefined, call("runtime.connect", name, tabId, frameId).then((r) => r.port));
    },
    // Manifest V2's way to run code in a tab; scripting.* is V3's.
    executeScript: api((...a) => {
      const [tabId, details] = a.length === 1 ? [null, a[0]] : a;
      return call("scripting.executeScript", {
        target: { tabId, allFrames: !!details.allFrames, frameIds: details.frameId !== undefined ? [details.frameId] : undefined },
        files: details.file ? [details.file] : undefined,
        code: details.code,
        runAt: details.runAt,
      });
    }),
    insertCSS: api((...a) => {
      const [tabId, details] = a.length === 1 ? [null, a[0]] : a;
      return call("scripting.insertCSS", {
        target: { tabId, allFrames: !!details.allFrames, frameIds: details.frameId !== undefined ? [details.frameId] : undefined },
        files: details.file ? [details.file] : undefined,
        css: details.code,
      });
    }),
    removeCSS: noop(undefined),
    Tab: function () {},
    TabStatus: { UNLOADED: "unloaded", LOADING: "loading", COMPLETE: "complete" },
    WindowType: { NORMAL: "normal", POPUP: "popup", PANEL: "panel", APP: "app", DEVTOOLS: "devtools" },
  };

  const windows = {
    WINDOW_ID_NONE: -1,
    WINDOW_ID_CURRENT: -2,
    onCreated: Event(),
    onRemoved: Event(),
    onFocusChanged: Event(),
    onBoundsChanged: Event(),
    get: remote("windows.get"),
    getCurrent: remote("windows.getCurrent"),
    getLastFocused: remote("windows.getCurrent"),
    getAll: remote("windows.getAll"),
    create: remote("windows.create"),
    update: remote("windows.update"),
    remove: remote("windows.remove"),
    WindowType: { NORMAL: "normal", POPUP: "popup", PANEL: "panel", APP: "app", DEVTOOLS: "devtools" },
    WindowState: { NORMAL: "normal", MINIMIZED: "minimized", MAXIMIZED: "maximized", FULLSCREEN: "fullscreen", LOCKED_FULLSCREEN: "locked-fullscreen" },
    CreateType: { NORMAL: "normal", POPUP: "popup", PANEL: "panel" },
  };

  // --- Scripting ----------------------------------------------------

  const scripting = {
    ExecutionWorld: { ISOLATED: "ISOLATED", MAIN: "MAIN" },
    executeScript: api((injection) => {
      const copy = Object.assign({}, injection);
      if (typeof copy.func === "function") {
        // The function travels as source and runs in the target frame with
        // its arguments as JSON, as Chrome does it.
        copy.func = String(copy.func);
        copy.args = (copy.args || []).map((a) => (a === undefined ? null : a));
      } else if (copy.function) {
        copy.func = String(copy.function);
        delete copy.function;
      }
      return call("scripting.executeScript", copy);
    }),
    insertCSS: remote("scripting.insertCSS"),
    removeCSS: remote("scripting.removeCSS"),
    registerContentScripts: remote("scripting.registerContentScripts"),
    unregisterContentScripts: remote("scripting.unregisterContentScripts"),
    updateContentScripts: remote("scripting.updateContentScripts"),
    getRegisteredContentScripts: remote("scripting.getRegisteredContentScripts"),
  };

