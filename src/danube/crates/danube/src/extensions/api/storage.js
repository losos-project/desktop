  // --- Storage --------------------------------------------------------

  const storage = { onChanged: Event() };
  for (const area of ["local", "sync", "session", "managed"]) {
    storage[area] = {
      get: api((keys) => call("storage.get", area, keys === undefined ? null : keys)),
      set: api((items) => call("storage.set", area, items)),
      remove: api((keys) => call("storage.remove", area, keys)),
      clear: api(() => call("storage.clear", area)),
      getBytesInUse: api((keys) => call("storage.getBytesInUse", area, keys === undefined ? null : keys)),
      setAccessLevel: noop(undefined),
      getKeys: api(async () => Object.keys(await call("storage.get", area, null))),
      onChanged: Event(),
      QUOTA_BYTES: area === "sync" ? 102400 : 10485760,
    };
  }
  storage.sync.QUOTA_BYTES_PER_ITEM = 8192;
  storage.sync.MAX_ITEMS = 512;
  storage.sync.MAX_WRITE_OPERATIONS_PER_HOUR = 1800;
  storage.sync.MAX_WRITE_OPERATIONS_PER_MINUTE = 120;
  storage.AccessLevel = { TRUSTED_CONTEXTS: "TRUSTED_CONTEXTS", TRUSTED_AND_UNTRUSTED_CONTEXTS: "TRUSTED_AND_UNTRUSTED_CONTEXTS" };

