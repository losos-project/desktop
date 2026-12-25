  let next = 1;

  // One call: the event the bridge hears, and the answer it sends back
  // with the same id. Aborting tells Danube to stop asking the key.
  const ask = (op, options) =>
    new Promise((resolve, reject) => {
      const signal = options.signal;
      if (signal?.aborted) {
        reject(signal.reason ?? new DOMException("The request was aborted.", "AbortError"));
        return;
      }
      const id = next++;
      const answered = (event) => {
        const answer = JSON.parse(event.detail);
        if (answer.id !== id) return;
        document.removeEventListener(ANSWER, answered);
        signal?.removeEventListener("abort", aborted);
        if (answer.error) {
          reject(new DOMException(answer.error.message, answer.error.name));
        } else {
          resolve(new PublicKeyCredential(MINE, answer.credential));
        }
      };
      const aborted = () => {
        document.removeEventListener(ANSWER, answered);
        document.dispatchEvent(
          new CustomEvent(REQUEST, { detail: JSON.stringify({ id, op: "cancel" }) }),
        );
        reject(signal.reason ?? new DOMException("The request was aborted.", "AbortError"));
      };
      document.addEventListener(ANSWER, answered);
      signal?.addEventListener("abort", aborted, { once: true });
      document.dispatchEvent(
        new CustomEvent(REQUEST, {
          detail: JSON.stringify({
            id,
            op,
            publicKey: serialise(options.publicKey),
          }),
        }),
      );
    });

  // A conditional request waits for the autofill Danube does not have:
  // it ends only when the page aborts it, and never puts up the bar.
  const never = (signal) =>
    new Promise((_, reject) =>
      signal?.addEventListener(
        "abort",
        () => reject(signal.reason ?? new DOMException("The request was aborted.", "AbortError")),
        { once: true },
      ),
    );

  class CredentialsContainer {
    constructor(token) {
      if (token !== MINE) illegal();
    }
    create(options = {}) {
      if (!options.publicKey) {
        return Promise.reject(
          new DOMException("Only public key credentials are supported.", "NotSupportedError"),
        );
      }
      return ask("create", options);
    }
    get(options = {}) {
      if (!options.publicKey) return Promise.resolve(null);
      if (options.mediation === "conditional") return never(options.signal);
      return ask("get", options);
    }
    store() {
      return Promise.reject(
        new DOMException("Only public key credentials are supported.", "NotSupportedError"),
      );
    }
    preventSilentAccess() {
      return Promise.resolve();
    }
  }

  const credentials = new CredentialsContainer(MINE);
  Object.defineProperty(Navigator.prototype, "credentials", {
    get: () => credentials,
    configurable: true,
    enumerable: true,
  });
  for (const type of [
    Credential,
    CredentialsContainer,
    PublicKeyCredential,
    AuthenticatorResponse,
    AuthenticatorAttestationResponse,
    AuthenticatorAssertionResponse,
  ]) {
    Object.defineProperty(window, type.name, {
      value: type,
      writable: true,
      configurable: true,
    });
  }
})();
