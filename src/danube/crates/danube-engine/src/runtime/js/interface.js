  // --- Smaller namespaces -----------------------------------------------

  const alarms = {
    onAlarm: Event(),
    create: api((...a) => (a.length === 1 ? call("alarms.create", "", a[0]) : call("alarms.create", a[0], a[1]))),
    get: api((name) => call("alarms.get", name === undefined ? "" : name)),
    getAll: remote("alarms.getAll"),
    clear: api((name) => call("alarms.clear", name === undefined ? "" : name)),
    clearAll: remote("alarms.clearAll"),
  };

  const i18n = {
    getUILanguage: () => config.lang,
    getAcceptLanguages: noop([config.lang]),
    detectLanguage: noop({ isReliable: false, languages: [] }),
    getMessage(name, substitutions) {
      const entry = config.messages[String(name).toLowerCase()];
      if (!entry) return "";
      const subs = substitutions === undefined ? [] : Array.isArray(substitutions) ? substitutions : [substitutions];
      const sub = (text) => String(text).replace(/\$(\d)/g, (_, n) => (n === "0" ? "" : subs[n - 1] === undefined ? "" : String(subs[n - 1])));
      let out = String(entry.message || "");
      out = out.replace(/\$([A-Za-z0-9_@]+)\$/g, (whole, key) => {
        const placeholders = entry.placeholders || {};
        const found = Object.keys(placeholders).find((k) => k.toLowerCase() === key.toLowerCase());
        return found ? sub(placeholders[found].content || "") : whole;
      });
      return sub(out).replace(/\$\$/g, "$");
    },
  };

  const action = {
    onClicked: Event(),
    onUserSettingsChanged: Event(),
    setBadgeText: remote("action.setBadgeText"),
    getBadgeText: remote("action.getBadgeText"),
    setBadgeBackgroundColor: noop(undefined),
    getBadgeBackgroundColor: noop([0, 0, 0, 0]),
    setBadgeTextColor: noop(undefined),
    getBadgeTextColor: noop([255, 255, 255, 255]),
    setTitle: remote("action.setTitle"),
    getTitle: remote("action.getTitle"),
    setIcon: noop(undefined),
    setPopup: remote("action.setPopup"),
    getPopup: remote("action.getPopup"),
    enable: noop(undefined),
    disable: noop(undefined),
    isEnabled: noop(true),
    getUserSettings: noop({ isOnToolbar: true }),
    openPopup: remote("action.openPopup"),
  };

  const commands = {
    onCommand: Event(),
    getAll: remote("commands.getAll"),
  };

  const notifications = {
    onClicked: Event(),
    onClosed: Event(),
    onButtonClicked: Event(),
    onShowSettings: Event(),
    onPermissionLevelChanged: Event(),
    create: api((...a) => (a.length === 1 ? call("notifications.create", "", a[0]) : call("notifications.create", a[0] || "", a[1]))),
    update: noop(false),
    clear: noop(true),
    getAll: noop({}),
    getPermissionLevel: noop("granted"),
    TemplateType: { BASIC: "basic", IMAGE: "image", LIST: "list", PROGRESS: "progress" },
    PermissionLevel: { GRANTED: "granted", DENIED: "denied" },
  };

