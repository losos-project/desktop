  const tabGroups = { TAB_GROUP_ID_NONE: -1, onCreated: Event(), onUpdated: Event(), onRemoved: Event(), onMoved: Event(), get: noop(undefined), query: noop([]), update: noop(undefined), move: noop(undefined) };
  const declarativeNetRequest = { updateDynamicRules: noop(undefined), getDynamicRules: noop([]), updateSessionRules: noop(undefined), getSessionRules: noop([]), updateEnabledRulesets: noop(undefined), getEnabledRulesets: noop([]), onRuleMatchedDebug: Event() };
  const history = { onVisited: Event(), onVisitRemoved: Event(), search: noop([]), addUrl: noop(undefined), deleteUrl: noop(undefined), deleteAll: noop(undefined) };
  const bookmarks = { onCreated: Event(), onRemoved: Event(), onChanged: Event(), getTree: noop([]), search: noop([]), create: noop(undefined), remove: noop(undefined) };
  const browsingData = { remove: noop(undefined), removeCache: noop(undefined), removeCookies: noop(undefined), removeLocalStorage: noop(undefined), settings: noop({ options: {}, dataToRemove: {}, dataRemovalPermitted: {} }) };
  const clipboard = { setImageData: noop(undefined), onClipboardDataChanged: Event() };
  const system = { display: { getInfo: noop([]) }, cpu: { getInfo: noop({ numOfProcessors: 1, archName: config.platform.arch, modelName: "", features: [], processors: [] }) }, memory: { getInfo: noop({ capacity: 0, availableCapacity: 0 }) } };
  const fontSettings = { getFont: noop({ fontId: "" }), getDefaultFontSize: noop({ pixelSize: 16 }) };
  const topSites = { get: noop([]) };
  const search = { query: noop(undefined), Disposition: { CURRENT_TAB: "CURRENT_TAB", NEW_TAB: "NEW_TAB", NEW_WINDOW: "NEW_WINDOW" } };
  const sessions = { MAX_SESSION_RESULTS: 25, getRecentlyClosed: noop([]), getDevices: noop([]), restore: noop(undefined), onChanged: Event() };
  const identity = { getAuthToken: api(async () => { throw new Error("identity is not available in Danube"); }), launchWebAuthFlow: api(async () => { throw new Error("identity is not available in Danube"); }), getRedirectURL: (path) => "https://" + EXT + ".chromiumapp.org/" + (path || ""), getProfileUserInfo: noop({ email: "", id: "" }), onSignInChanged: Event() };
  const omnibox = { onInputStarted: Event(), onInputChanged: Event(), onInputEntered: Event(), onInputCancelled: Event(), onDeleteSuggestion: Event(), setDefaultSuggestion: noop(undefined) };
  const power = { requestKeepAwake: () => {}, releaseKeepAwake: () => {}, reportActivity: noop(undefined) };
  const tts = { speak: noop(undefined), stop: () => {}, isSpeaking: noop(false), getVoices: noop([]) };
  const pageAction = action;
  const browserAction = action;
  const userScripts = { register: noop(undefined), getScripts: noop([]), unregister: noop(undefined), update: noop(undefined), configureWorld: noop(undefined) };

  const chrome = {
    runtime, storage, tabs, windows, scripting, alarms, i18n, action, browserAction, pageAction, commands, notifications,
    downloads, webNavigation, permissions, offscreen, privacy, management, idle, contextMenus, webRequest, cookies, sidePanel,
    extension, dom, tabGroups, declarativeNetRequest, history, bookmarks, browsingData, clipboard, system, fontSettings, topSites,
    search, sessions, identity, omnibox, power, tts, userScripts,
  };
  // The same object answers as `browser`, so the promise-based code written
  // for Firefox (or against webextension-polyfill) works unchanged.
  Object.defineProperty(globalThis, "chrome", { value: chrome, configurable: true, writable: true, enumerable: true });
  Object.defineProperty(globalThis, "browser", { value: chrome, configurable: true, writable: true, enumerable: true });

  // Extensions sniff the User-Agent for their browser; Chrome's paths are
  // the ones they test and ours implement, so this world sees Chrome's
  // string. The page's own world keeps WebKit's.
  if (config.ua) {
    try {
      Object.defineProperty(Object.getPrototypeOf(navigator), "userAgent", { get: () => config.ua, configurable: true });
      Object.defineProperty(Object.getPrototypeOf(navigator), "vendor", { get: () => "Google Inc.", configurable: true });
    } catch (e) {}
  }

  // Chrome has the explicit resource management symbols and WPE's
  // JavaScriptCore does not yet; code compiled by TypeScript for `using`
  // throws without them (Bitwarden's popup does). Its own documentation
  // gives these two lines as the polyfill.
  if (!Symbol.dispose) Object.defineProperty(Symbol, "dispose", { value: Symbol("Symbol.dispose") });
  if (!Symbol.asyncDispose) Object.defineProperty(Symbol, "asyncDispose", { value: Symbol("Symbol.asyncDispose") });

