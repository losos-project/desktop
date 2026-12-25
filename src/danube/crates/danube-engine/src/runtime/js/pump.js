  // The engine's deliveries: one `wait` at a time, answered with whatever
  // has queued up; each item that wants an answer gets an `ack`.
  async function pump() {
    try {
      await ready;
    } catch (e) {
      return;
    }
    for (;;) {
      let items;
      try {
        items = await raw(ctx, "wait", []);
      } catch (e) {
        // The engine forgot this context: its page is going, and nothing
        // more will come, or it was busy and registers again.
        try {
          await rejoin(e);
        } catch (e) {
          return;
        }
        continue;
      }
      for (const item of items || []) {
        let result;
        try {
          result = deliver(item);
        } catch (e) {
          console.error("danube: an extension delivery failed:", e);
          result = { error: String(e) };
        }
        if (!item.ack) continue;
        Promise.resolve(result)
          .then(
            (value) => (value === undefined ? null : value),
            (e) => ({ error: String((e && e.message) || e) })
          )
          .then((value) => {
            // A result that cannot be sent (a DOM node, say) goes as null,
            // as Chrome's structured clone would refuse it too.
            try {
              JSON.stringify(value);
            } catch (e) {
              value = { value: null };
            }
            return raw(ctx, "ack", [item.seq, value]);
          })
          .catch(() => {});
      }
    }
  }
  pump();

  const danube = { call, ready: first.then(() => undefined) };
  if (config.kind === "background" && config.serviceWorker) {
    danube.swStarted = serviceWorker();
  } else if (config.kind === "background") {
    // A background page is ready once its scripts ran.
    addEventListener("load", () => tell("ready"));
  }
  Object.defineProperty(globalThis, "__danube", { value: danube, configurable: false, writable: false, enumerable: false });
})();
