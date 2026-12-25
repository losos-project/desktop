  // A privacy setting the extension may read (and think it set): Danube
  // has no password saving or form filling of its own to turn off.
  function setting(value) {
    return {
      get: noop({ value, levelOfControl: "not_controllable" }),
      set: noop(undefined),
      clear: noop(undefined),
      onChange: Event(),
    };
  }
  const privacy = {
    services: {
      passwordSavingEnabled: setting(false),
      autofillEnabled: setting(false),
      autofillAddressEnabled: setting(false),
      autofillCreditCardEnabled: setting(false),
      safeBrowsingEnabled: setting(false),
      searchSuggestEnabled: setting(false),
      spellingServiceEnabled: setting(false),
      translationServiceEnabled: setting(false),
      alternateErrorPagesEnabled: setting(false),
    },
    network: { networkPredictionEnabled: setting(false), webRTCIPHandlingPolicy: setting("default") },
    websites: { thirdPartyCookiesAllowed: setting(false), hyperlinkAuditingEnabled: setting(false), referrersEnabled: setting(true), doNotTrackEnabled: setting(false) },
  };

  const management = {
    getSelf: api(async () => ({
      id: EXT,
      name: config.manifest.name,
      shortName: config.manifest.short_name || config.manifest.name,
      description: config.manifest.description || "",
      version: config.manifest.version,
      enabled: true,
      mayDisable: true,
      isApp: false,
      type: "extension",
      installType: "development",
      permissions: config.manifest.permissions || [],
      hostPermissions: config.manifest.host_permissions || [],
      homepageUrl: config.manifest.homepage_url,
      optionsUrl: config.manifest.options_page ? runtime.getURL(config.manifest.options_page) : "",
    })),
    getAll: noop([]),
    get: noop(undefined),
    onEnabled: Event(),
    onDisabled: Event(),
    onInstalled: Event(),
    onUninstalled: Event(),
  };

  const idle = {
    onStateChanged: Event(),
    queryState: noop("active"),
    setDetectionInterval: () => {},
    getAutoLockDelay: noop(0),
  };

  let nextMenu = 1;
  const contextMenus = {
    ACTION_MENU_TOP_LEVEL_LIMIT: 6,
    onClicked: Event(),
    create: (props, callback) => {
      const id = props && props.id !== undefined ? props.id : nextMenu++;
      if (callback) Promise.resolve().then(callback);
      return id;
    },
    update: noop(undefined),
    remove: noop(undefined),
    removeAll: noop(undefined),
    ContextType: { ALL: "all", PAGE: "page", FRAME: "frame", SELECTION: "selection", LINK: "link", EDITABLE: "editable", IMAGE: "image", VIDEO: "video", AUDIO: "audio", LAUNCHER: "launcher", BROWSER_ACTION: "browser_action", PAGE_ACTION: "page_action", ACTION: "action" },
    ItemType: { NORMAL: "normal", CHECKBOX: "checkbox", RADIO: "radio", SEPARATOR: "separator" },
  };

  // Request interception is WebKit's content blockers' job (docs/adblock.md),
  // not an extension's; listeners are accepted and never called.
  function webRequestEvent() {
    const event = Event();
    event.addListener = () => {};
    return event;
  }
  const webRequest = {
    MAX_HANDLER_BEHAVIOR_CHANGED_CALLS_PER_10_MINUTES: 20,
    onBeforeRequest: webRequestEvent(),
    onBeforeSendHeaders: webRequestEvent(),
    onSendHeaders: webRequestEvent(),
    onHeadersReceived: webRequestEvent(),
    onAuthRequired: webRequestEvent(),
    onResponseStarted: webRequestEvent(),
    onBeforeRedirect: webRequestEvent(),
    onCompleted: webRequestEvent(),
    onErrorOccurred: webRequestEvent(),
    handlerBehaviorChanged: noop(undefined),
  };

  const cookies = {
    onChanged: Event(),
    get: noop(null),
    getAll: noop([]),
    set: noop(null),
    remove: noop(null),
    getAllCookieStores: noop([{ id: "0", tabIds: [] }]),
  };

  const sidePanel = {
    setOptions: noop(undefined),
    getOptions: noop({ enabled: false }),
    setPanelBehavior: noop(undefined),
    getPanelBehavior: noop({ openPanelOnActionClick: false }),
    open: api(async () => {
      throw new Error("The side panel is not available in Danube");
    }),
  };

  const extension = {
    inIncognitoContext: false,
    getURL: runtime.getURL,
    // Other views run in their own web processes here, so none can be
    // handed over as a window; an extension that asks sees no views open.
    getViews: () => [],
    getBackgroundPage: () => null,
    isAllowedIncognitoAccess: noop(false),
    isAllowedFileSchemeAccess: noop(false),
    setUpdateUrlData: () => {},
    ViewType: { TAB: "tab", POPUP: "popup" },
    onRequest: Event(),
    onRequestExternal: Event(),
  };
  Object.defineProperty(extension, "lastError", { get: () => lastError, enumerable: true });

  const dom = {
    // A closed shadow root is WebKit's to keep; the open ones are enough
    // for form fields inside components.
    openOrClosedShadowRoot: (element) => (element && element.shadowRoot) || null,
  };

