  class AuthenticatorResponse {
    #clientDataJSON;
    constructor(token, clientDataJSON) {
      if (token !== MINE) illegal();
      this.#clientDataJSON = fromBase64url(clientDataJSON);
    }
    get clientDataJSON() {
      return this.#clientDataJSON;
    }
  }

  class AuthenticatorAttestationResponse extends AuthenticatorResponse {
    #r;
    constructor(token, r) {
      if (token !== MINE) illegal();
      super(token, r.clientDataJSON);
      this.#r = r;
    }
    get attestationObject() {
      return fromBase64url(this.#r.attestationObject);
    }
    getTransports() {
      return [...this.#r.transports];
    }
    getAuthenticatorData() {
      return fromBase64url(this.#r.authenticatorData);
    }
    getPublicKey() {
      return this.#r.publicKey == null ? null : fromBase64url(this.#r.publicKey);
    }
    getPublicKeyAlgorithm() {
      return this.#r.publicKeyAlgorithm;
    }
  }

  class AuthenticatorAssertionResponse extends AuthenticatorResponse {
    #r;
    constructor(token, r) {
      if (token !== MINE) illegal();
      super(token, r.clientDataJSON);
      this.#r = r;
    }
    get authenticatorData() {
      return fromBase64url(this.#r.authenticatorData);
    }
    get signature() {
      return fromBase64url(this.#r.signature);
    }
    get userHandle() {
      return this.#r.userHandle == null ? null : fromBase64url(this.#r.userHandle);
    }
  }

  class Credential {
    #id;
    constructor(token, id) {
      if (token !== MINE) illegal();
      this.#id = id;
    }
    get id() {
      return this.#id;
    }
    get type() {
      return "public-key";
    }
  }

  class PublicKeyCredential extends Credential {
    #answer;
    #response;
    constructor(token, answer) {
      if (token !== MINE) illegal();
      super(token, answer.id);
      this.#answer = answer;
      this.#response =
        "attestationObject" in answer.response
          ? new AuthenticatorAttestationResponse(MINE, answer.response)
          : new AuthenticatorAssertionResponse(MINE, answer.response);
    }
    get rawId() {
      return fromBase64url(this.#answer.id);
    }
    get response() {
      return this.#response;
    }
    get authenticatorAttachment() {
      return this.#answer.authenticatorAttachment;
    }
    getClientExtensionResults() {
      return structuredClone(this.#answer.clientExtensionResults);
    }
    // What the specification's toJSON gives: the buffers as base64url,
    // which is how they came.
    toJSON() {
      const { publicKeyAlgorithm, ...response } = this.#answer.response;
      return {
        id: this.#answer.id,
        rawId: this.#answer.id,
        type: "public-key",
        authenticatorAttachment: this.#answer.authenticatorAttachment,
        response:
          "attestationObject" in response ? { ...response, publicKeyAlgorithm } : response,
        clientExtensionResults: this.getClientExtensionResults(),
      };
    }
    // No key is built into the computer, and Danube offers no passkeys
    // in the address bar's autofill.
    static isUserVerifyingPlatformAuthenticatorAvailable() {
      return Promise.resolve(false);
    }
    static isConditionalMediationAvailable() {
      return Promise.resolve(false);
    }
    static getClientCapabilities() {
      return Promise.resolve({
        conditionalCreate: false,
        conditionalGet: false,
        hybridTransport: false,
        passkeyPlatformAuthenticator: false,
        userVerifyingPlatformAuthenticator: false,
        relatedOrigins: false,
        signalAllAcceptedCredentials: false,
        signalCurrentUserDetails: false,
        signalUnknownCredential: false,
      });
    }
    // The JSON forms some sites build their options from.
    static parseCreationOptionsFromJSON(json) {
      return {
        ...json,
        challenge: fromBase64url(json.challenge),
        user: { ...json.user, id: fromBase64url(json.user.id) },
        excludeCredentials: (json.excludeCredentials ?? []).map((c) => ({
          ...c,
          id: fromBase64url(c.id),
        })),
      };
    }
    static parseRequestOptionsFromJSON(json) {
      return {
        ...json,
        challenge: fromBase64url(json.challenge),
        allowCredentials: (json.allowCredentials ?? []).map((c) => ({
          ...c,
          id: fromBase64url(c.id),
        })),
      };
    }
  }
