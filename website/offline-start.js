// Starts the offline copy with src/offline-entry.js, which says why.

module.exports = () => ({
  name: 'offline-start',
  configureWebpack: (config, isServer) =>
    isServer
      ? {}
      : { mergeStrategy: { entry: 'replace' }, entry: require.resolve('./src/offline-entry.js') },
});
