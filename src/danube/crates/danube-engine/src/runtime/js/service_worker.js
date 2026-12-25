  // --- A service worker's page -------------------------------------------
  // A Manifest V3 background is a service worker; Danube runs it in a page
  // made for it, with the worker globals it reaches for.
  function serviceWorker() {
    const installed = [];
    const registration = {
      scope: BASE,
      active: { state: "activated", scriptURL: location.href, postMessage() {} },
      installing: null,
      waiting: null,
      navigationPreload: { enable: async () => {}, disable: async () => {}, getState: async () => ({ enabled: false }) },
      update: async () => registration,
      unregister: async () => true,
      addEventListener() {},
      removeEventListener() {},
    };
    globalThis.registration = registration;
    globalThis.clients = {
      matchAll: async () => [],
      get: async () => undefined,
      openWindow: async (url) => {
        await tabs.create({ url });
        return null;
      },
      claim: async () => {},
    };
    globalThis.skipWaiting = async () => {};
    globalThis.serviceWorker = { state: "activated", scriptURL: location.href, addEventListener() {}, removeEventListener() {} };
    globalThis.ServiceWorkerGlobalScope = Object.getPrototypeOf(globalThis).constructor;
    // A worker's importScripts: fetched synchronously, as a worker would,
    // and run in the global scope. The generated page is served with
    // 'unsafe-eval' for this alone.
    globalThis.importScripts = function (...urls) {
      for (const url of urls) {
        const request = new XMLHttpRequest();
        request.open("GET", new URL(url, location.href).href, false);
        request.send();
        if (request.status !== 200 && request.status !== 0) throw new Error("importScripts: cannot load " + url);
        (0, eval)(request.responseText + "\n//# sourceURL=" + url);
      }
    };
    return function started() {
      for (const type of ["install", "activate"]) {
        const event = new window.Event(type);
        event.waitUntil = (p) => Promise.resolve(p).catch(() => {});
        globalThis.dispatchEvent(event);
        if (typeof globalThis["on" + type] === "function") globalThis["on" + type](event);
      }
      tell("ready");
    };
  }

