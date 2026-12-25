  // --- Messaging ------------------------------------------------------

  const runtime = {};
  runtime.id = EXT;
  runtime.getURL = (path) => BASE + String(path || "").replace(/^\/+/, "");
  runtime.getManifest = () => JSON.parse(JSON.stringify(config.manifest));
  runtime.onMessage = Event();
  runtime.onMessageExternal = Event();
  runtime.onConnect = Event();
  runtime.onConnectExternal = Event();
  runtime.onInstalled = Event();
  runtime.onStartup = Event();
  runtime.onSuspend = Event();
  runtime.onSuspendCanceled = Event();
  runtime.onUpdateAvailable = Event();
  runtime.onRestartRequired = Event();
  Object.defineProperty(runtime, "lastError", { get: () => lastError, enumerable: true });

  // runtime.sendMessage(message), (message, options), (extensionId,
  // message), (extensionId, message, options), each with an optional
  // callback, which `api` already took.
  runtime.sendMessage = api((...args) => {
    // With two or more arguments and a string (or nothing) first, that is
    // an extension id and the message comes second.
    const [a, b] = args;
    const message = args.length >= 2 && (typeof a === "string" || a === null || a === undefined) ? b : a;
    return call("runtime.sendMessage", message === undefined ? null : message);
  });
  runtime.getPlatformInfo = noop(config.platform);
  runtime.getBrowserInfo = noop({ name: "Danube", vendor: "LosOS", version: config.version, buildID: "" });
  runtime.getContexts = remote("runtime.getContexts");
  runtime.openOptionsPage = remote("runtime.openOptionsPage");
  runtime.reload = () => tell("runtime.reload");
  runtime.requestUpdateCheck = noop(["no_update", { version: "" }]);
  runtime.setUninstallURL = noop(undefined);
  runtime.getBackgroundPage = noop(null);
  runtime.restart = () => {};
  runtime.connectNative = () => {
    throw new Error("Native messaging is not available in Danube");
  };
  runtime.sendNativeMessage = api(async () => {
    throw new Error("Native messaging is not available in Danube");
  });
  runtime.OnInstalledReason = { INSTALL: "install", UPDATE: "update", CHROME_UPDATE: "chrome_update", SHARED_MODULE_UPDATE: "shared_module_update" };
  runtime.PlatformOs = { MAC: "mac", WIN: "win", ANDROID: "android", CROS: "cros", LINUX: "linux", OPENBSD: "openbsd" };
  runtime.PlatformArch = { ARM: "arm", ARM64: "arm64", X86_32: "x86-32", X86_64: "x86-64" };
  runtime.ContextType = { TAB: "TAB", POPUP: "POPUP", BACKGROUND: "BACKGROUND", OFFSCREEN_DOCUMENT: "OFFSCREEN_DOCUMENT", SIDE_PANEL: "SIDE_PANEL" };
  runtime.RequestUpdateCheckStatus = { THROTTLED: "throttled", NO_UPDATE: "no_update", UPDATE_AVAILABLE: "update_available" };
  runtime.MessageSender = function () {};
  runtime.Port = function () {};

  // Ports. One made here has its engine id once `runtime.connect` is
  // answered, and queues what is posted until then; one the engine
  // delivers knows its id from the start.
  const ports = new Map();
  function makePort(name, sender, idPromise) {
    let id = null;
    let open = true;
    const port = {
      name,
      sender,
      onMessage: Event(),
      onDisconnect: Event(),
      postMessage(message) {
        if (!open) throw new Error("Attempting to use a disconnected port object");
        idPromise.then((i) => call("port.post", i, message === undefined ? null : message)).catch(() => {});
      },
      disconnect() {
        if (!open) return;
        open = false;
        idPromise.then((i) => {
          ports.delete(i);
          tell("port.disconnect", i);
        });
      },
      _closed() {
        if (!open) return;
        open = false;
        if (id !== null) ports.delete(id);
        port.onDisconnect._fire(port);
      },
    };
    idPromise.then((i) => {
      id = i;
      if (open) ports.set(i, port);
      else ports.delete(i);
    });
    return port;
  }
  runtime.connect = (...args) => {
    let info = args.length >= 2 ? args[1] : typeof args[0] === "string" ? undefined : args[0];
    const name = (info && info.name) || "";
    return makePort(name, undefined, call("runtime.connect", name, null, null).then((r) => r.port));
  };

