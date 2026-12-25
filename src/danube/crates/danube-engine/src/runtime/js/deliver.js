  // --- What the engine delivers ---------------------------------------

  const pendingResponses = new Set();
  function sender(s) {
    return s || { id: EXT };
  }
  function deliver(item) {
    switch (item.t) {
      case "message": {
        let answered = false;
        let async = false;
        const sendResponse = (response) => {
          if (answered) return;
          answered = true;
          tell("respond", item.id, response === undefined ? null : response);
        };
        const results = runtime.onMessage._fire(item.msg, sender(item.sender), sendResponse);
        for (const r of results) {
          if (r === true) async = true;
          else if (r && typeof r.then === "function") {
            // Firefox's convention: a promise is the response.
            async = true;
            r.then(sendResponse, (e) => sendResponse(undefined));
          }
        }
        if (!async && !answered) return { handled: false };
        return { handled: true };
      }
      case "connect": {
        if (!runtime.onConnect.hasListeners()) return { accepted: false };
        const port = makePort(item.name, sender(item.sender), Promise.resolve(item.port));
        ports.set(item.port, port);
        runtime.onConnect._fire(port);
        return { accepted: true };
      }
      case "portmsg": {
        const port = ports.get(item.port);
        if (port) port.onMessage._fire(item.msg, port);
        return { delivered: !!port };
      }
      case "disconnect": {
        const port = ports.get(item.port);
        if (port) port._closed();
        return {};
      }
      case "event": {
        const ns = chrome[item.ns];
        const event = ns && ns[item.ev];
        if (event && event._fire) event._fire(...item.args);
        // storage.onChanged also fires on the area itself.
        if (item.ns === "storage" && item.ev === "onChanged") {
          const area = storage[item.args[1]];
          if (area) area.onChanged._fire(item.args[0]);
        }
        return {};
      }
      case "exec": {
        // chrome.scripting.executeScript in this world; a promise it gives
        // is waited for, as Chrome does.
        const value = (0, eval)(item.code);
        return Promise.resolve(value).then((v) => ({ value: v === undefined ? null : v }));
      }
      case "command": {
        if (item.name === "_execute_action" || item.name === "_execute_browser_action") action.onClicked._fire(item.tab);
        else commands.onCommand._fire(item.name, item.tab);
        return {};
      }
      default:
        return {};
    }
  }

