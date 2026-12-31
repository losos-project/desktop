// The page that runs derisk in the browser (src/try/Try.js), and the build it
// runs: derisk's own GPUI apps compiled to WebAssembly by its
// scripts/build-web.sh, in the folder DERISK_WEB names. Without that folder,
// as in the offline copy (browsers load no WebAssembly from file:// URLs) and
// in a plain `bun run build`, the site has neither the page nor a link to it.

const fs = require('node:fs/promises');
const path = require('node:path');

const from = process.env.DERISK_WEB && !process.env.DOCS_OFFLINE ? path.resolve(process.env.DERISK_WEB) : null;

module.exports = (context) => ({
  name: 'derisk-demo',
  async contentLoaded({ actions }) {
    if (!from) return;
    actions.addRoute({
      path: `${context.baseUrl}try`,
      component: '@site/src/try/Try.js',
      exact: true,
    });
  },
  async postBuild({ outDir }) {
    if (!from) return;
    // Not derisk/: GitHub Pages answers /derisk with a folder of that name
    // before it looks for derisk.html, the page docs/derisk.md makes.
    const to = path.join(outDir, 'derisk-demo');
    await fs.cp(from, to, { recursive: true });
    // Not index.html: a server that serves the folder without its last slash,
    // as `docusaurus serve` does, would have the page look for its files one
    // folder up.
    await fs.rename(path.join(to, 'index.html'), path.join(to, 'demo.html'));
  },
});

module.exports.built = Boolean(from);
