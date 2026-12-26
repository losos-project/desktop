// The bridge between webauthn.js in the page and Danube (danube-webauthn), in
// a world of Danube's own in the top frame. Only this world has the
// message handler, so a page reaches Danube through the bridge alone, and
// an embedded frame, which has no bridge, cannot reach it at all. The
// request and answer cross the two worlds as event details, which stay
// strings. The page writes the request, but which page it is, this world
// says: `origin` is always this document's own.
(() => {
  const REQUEST = "danube-webauthn-request";
  const ANSWER = "danube-webauthn-answer";
  const handler = window.webkit.messageHandlers.danubeWebAuthn;

  const answer = (id, body) =>
    document.dispatchEvent(
      new CustomEvent(ANSWER, { detail: JSON.stringify({ id, ...body }) }),
    );

  document.addEventListener(REQUEST, (event) => {
    if (typeof event.detail !== "string") return;
    let request;
    try {
      request = { ...JSON.parse(event.detail), origin: location.origin };
    } catch {
      return;
    }
    const { id } = request;
    handler.postMessage(JSON.stringify(request)).then(
      (reply) => {
        // A cancel has nothing to answer: the page has rejected already.
        if (reply === "{}") return;
        const parsed = JSON.parse(reply);
        answer(id, parsed.error ? { error: parsed.error } : { credential: parsed });
      },
      (error) => answer(id, { error: { name: "NotAllowedError", message: String(error) } }),
    );
  });
})();
