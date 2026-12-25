  // --- Events and the callback/promise convention ------------------------

  function Event() {
    const listeners = [];
    const event = {
      addListener(fn) {
        if (typeof fn === "function" && !listeners.includes(fn)) listeners.push(fn);
      },
      removeListener(fn) {
        const i = listeners.indexOf(fn);
        if (i >= 0) listeners.splice(i, 1);
      },
      hasListener(fn) {
        return listeners.includes(fn);
      },
      hasListeners() {
        return listeners.length > 0;
      },
      // Calls every listener, returning what each gave.
      _fire(...args) {
        return listeners.slice().map((fn) => {
          try {
            return fn(...args);
          } catch (e) {
            console.error("danube: an extension listener failed:", e);
            return undefined;
          }
        });
      },
    };
    return event;
  }

  let lastError = null;
  // Chrome's convention: with a callback last, the result goes to it and a
  // failure is chrome.runtime.lastError while it runs; without one, a
  // promise. `fn` returns a promise either way.
  function api(fn) {
    return function (...args) {
      let callback = null;
      if (args.length && typeof args[args.length - 1] === "function") callback = args.pop();
      const promise = Promise.resolve().then(() => fn(...args));
      if (!callback) return promise;
      promise.then(
        (value) => callback(value),
        (error) => {
          lastError = { message: String((error && error.message) || error) };
          try {
            callback();
          } finally {
            lastError = null;
          }
        }
      );
      return undefined;
    };
  }
  // A call the engine answers, with the arguments as given.
  const remote = (m) => api((...a) => call(m, ...a));
  const noop = (value) => api(async () => value);

