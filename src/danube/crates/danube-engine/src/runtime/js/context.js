// The chrome.* (and browser.*) API an extension's scripts see, run before
// any of them in every context Danube gives an extension: each content
// script's isolated world, the background page, the popup, an offscreen
// document, an options or other extension page in a tab, and an
// extension's iframe in a web page. WPE WebKit has no extension runtime,
// so this one is Danube's: every call becomes one message to the engine
// (runtime.rs) through WebKit's script message handler, whose reply
// settles the promise or calls the callback. What the engine has to tell
// a context (a message, a port, an event) comes back as the answer to a
// `wait` the context always keeps open; WebKit gives the engine no other
// way into a frame other than the main one.
//
// `__DANUBE_CONFIG__` is replaced by the engine with this context's
// configuration before injection: the extension's id and manifest, its
// messages for chrome.i18n, the world and kind the script runs in, and the
// secret that lets a main-world context prove it is an extension page.
(function () {
  "use strict";
  if (globalThis.__danube) return;
  const config = __DANUBE_CONFIG__;
  const EXT = config.id;
  const BASE = "chrome-extension://" + EXT + "/";
  const handler = globalThis.webkit && globalThis.webkit.messageHandlers && globalThis.webkit.messageHandlers.danube;
  if (!handler) return;
  // The handler is taken off `window.webkit` so that a page script cannot
  // find and call it; a closure keeps it for this file.
  const post = (text) => handler.postMessage(text);
  try {
    delete globalThis.webkit.messageHandlers.danube;
  } catch (e) {}

  // Every context tells the engine who it is first; calls made before the
  // answer wait for it, so a content script may message at once.
  let ctx = null;
  let me = { tab: null, frameId: 0, kind: config.kind, url: location.href };
  let leaving = false;
  function hello() {
    return raw(null, "hello", [{
      secret: config.secret,
      ext: EXT,
      url: location.href,
      world: config.world,
      kind: config.kind,
      top: globalThis === globalThis.top,
    }]).then((answer) => {
      ctx = answer.ctx;
      me = Object.assign(me, answer);
      return answer;
    });
  }
  let ready = hello();
  const first = ready;
  ready.catch((e) => console.warn("danube: extension context not registered:", e));

  async function raw(c, m, a) {
    const text = await post(JSON.stringify({ c, m, a }));
    return text === undefined || text === null || text === "" ? undefined : JSON.parse(text);
  }
  // The engine drops a context that has not come for its deliveries in a
  // while, taking its page for gone; a page that was only busy (deriving
  // a key, say) registers again and carries on.
  async function rejoin(e) {
    if (leaving || !String((e && e.message) || e).includes("unknown context")) throw e;
    ready = hello();
    await ready;
  }
  async function call(m, ...a) {
    await ready;
    try {
      return await raw(ctx, m, a);
    } catch (e) {
      await rejoin(e);
      return raw(ctx, m, a);
    }
  }
  // Fire-and-forget: the engine's answer is not waited for.
  function tell(m, ...a) {
    call(m, ...a).catch(() => {});
  }
  globalThis.addEventListener("pagehide", () => {
    leaving = true;
    tell("bye");
  });

