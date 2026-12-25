// Web Authentication in the page's own world of the top frame, which
// WebKit leaves out of this port (danube-webauthn). It defines what the
// specification has a page see, `navigator.credentials.create`/`get` and
// `PublicKeyCredential`, and turns each call into an event that
// webauthn-bridge.js, in Danube's own world, passes on. Only a secure
// context gets it, as the specification says.
(() => {
  if (!isSecureContext || "PublicKeyCredential" in window) return;

  const REQUEST = "danube-webauthn-request";
  const ANSWER = "danube-webauthn-answer";
  // Lets only this script make the objects a page is handed.
  const MINE = Symbol();

  const toBase64url = (source) => {
    const bytes =
      source instanceof ArrayBuffer
        ? new Uint8Array(source)
        : new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
    let binary = "";
    for (const b of bytes) binary += String.fromCharCode(b);
    return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  };
  const fromBase64url = (text) => {
    const binary = atob(text.replace(/-/g, "+").replace(/_/g, "/"));
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes.buffer;
  };
  // Every buffer in the options, wherever it is, goes as base64url; the
  // signal stays here.
  const serialise = (options) =>
    JSON.parse(
      JSON.stringify(options, (key, value) =>
        key === "signal"
          ? undefined
          : value instanceof ArrayBuffer || ArrayBuffer.isView(value)
            ? toBase64url(value)
            : value,
      ),
    );

  const illegal = () => {
    throw new TypeError("Illegal constructor");
  };
