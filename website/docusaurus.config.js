// The documentation site. Its pages are ../docs, the same Markdown files
// GitHub renders in the repository and the docs workflow copies to the wiki,
// so there is one copy of the text and this directory only lays it out.
//
// Where it is served from comes from the environment, never from this file:
// the workflow takes the URL and base path from actions/configure-pages and
// the repository from GITHUB_SERVER_URL and GITHUB_REPOSITORY, so a fork or a
// renamed repository publishes to its own Pages site unchanged. Without them,
// as in `bun run start`, it serves at the root of localhost.

const fs = require('node:fs');
const path = require('node:path');
const demo = require('./demo.js');
const prismTheme = require('./prism-theme.js');

const search = fs.readFileSync(path.join(__dirname, 'search-address.txt'), 'utf8').trim();

const repository =
  process.env.GITHUB_SERVER_URL && process.env.GITHUB_REPOSITORY
    ? `${process.env.GITHUB_SERVER_URL}/${process.env.GITHUB_REPOSITORY}`
    : undefined;
// Edit links point at the branch the docs live on, which the workflow reads
// from the repository's own default branch.
const editBranch = process.env.DOCS_EDIT_BRANCH;

/** @type {import('@docusaurus/types').Config} */
module.exports = {
  title: 'LosOS Desktop',
  tagline: 'A derisk desktop OS built as a NixOS configuration',
  favicon: 'img/logo.png',
  url: process.env.DOCS_URL || 'http://localhost:3000',
  // configure-pages gives the base path without its trailing slash, and an
  // empty one for a site served from a custom domain's root.
  baseUrl: `${(process.env.DOCS_BASE_PATH || '').replace(/\/+$/, '')}/`,
  trailingSlash: false,
  // DOCS_OFFLINE builds the copy the image ships for reading without a
  // network: hash routes, so every page loads from one index.html opened as
  // a file:// URL, with no server to map paths to files.
  // offline-sections.js adds a file per page and heading for the desktop's
  // error messages to open.
  ...(process.env.DOCS_OFFLINE
    ? {
      future: { experimental_router: 'hash' },
      clientModules: [require.resolve('./src/offline-anchor.js')],
    }
    : {}),

  onBrokenLinks: 'throw',
  // The pages are plain CommonMark, written to read the same on GitHub and
  // in the wiki. MDX would parse every `<arch>` and `{` in the prose as JSX.
  markdown: {
    format: 'md',
    hooks: { onBrokenMarkdownLinks: 'throw' },
    // The site's root is the landing page (src/pages/index.js), so the
    // overview that docs/index.md is moves to /overview. Front matter in the
    // file would do the same but shows as a table on GitHub, so it is added
    // here; the wiki still makes the same file its Home.
    parseFrontMatter: async (params) => {
      const result = await params.defaultParseFrontMatter(params);
      if (path.resolve(params.filePath) === path.join(__dirname, '..', 'docs', 'index.md')) {
        result.frontMatter.slug = '/overview';
      }
      // A page that opens with a callout would otherwise be described by
      // its marker (callouts.js).
      const description = require('./callouts.js').description(result.content);
      if (description && result.frontMatter.description === undefined) {
        result.frontMatter.description = description;
      }
      return result;
    },
  },

  // Read by the landing page, which leaves out what the offline copy has no
  // use for, and shows the count of the service images ping, if one is named.
  // `search` is where the search page's form goes without JavaScript.
  customFields: {
    offline: Boolean(process.env.DOCS_OFFLINE),
    search: process.env.DOCS_OFFLINE ? undefined : search,
    ping: process.env.DOCS_OFFLINE ? undefined : process.env.LOSOS_PING_URL,
  },

  plugins: [
    // Every page by its sidebar category and title, for the landing page's
    // index, so a page added to sidebars.js shows up there with nothing else
    // to change.
    require('./landing-data.js'),
    // What the search looks through (search-index.js).
    require('./search-index.js'),
    // Each channel's newest release, as the index losos-update-source reads
    // (release-index.js says why it is here).
    require('./release-index.js'),
    // GitHub's attestations of those (release-attestation.js).
    require('./release-attestation.js'),
    // The LosOS Flatpak remote (flatpak-index.js).
    require('./flatpak-index.js'),
    // derisk's own apps, to try in the page.
    demo,
    ...(process.env.DOCS_OFFLINE
      ? [require('./offline-sections.js'), require('./offline-start.js')]
      : []),
  ],

  presets: [
    [
      'classic',
      /** @type {import('@docusaurus/preset-classic').Options} */
      ({
        docs: {
          path: '../docs',
          routeBasePath: '/',
          // derisk's apps say where you are in the sidebar alone.
          breadcrumbs: false,
          sidebarPath: require.resolve('./sidebars.js'),
          // GitHub's `> [!NOTE]` callouts as admonitions (callouts.js).
          beforeDefaultRemarkPlugins: [require('./callouts.js')],
          editUrl:
            repository && editBranch
              ? ({ docPath }) => `${repository}/edit/${editBranch}/docs/${docPath}`
              : undefined,
        },
        blog: false,
        theme: {
          customCss: ['tokens', 'infima', 'shell', 'sidebar', 'page', 'checklist', 'callouts', 'search', 'lander-page'].map((name) =>
            require.resolve(`./src/css/${name}.css`),
          ),
        },
      }),
    ],
  ],

  themeConfig:
    /** @type {import('@docusaurus/preset-classic').ThemeConfig} */
    ({
      colorMode: { defaultMode: 'dark', respectPrefersColorScheme: true },
      navbar: {
        title: 'LosOS Desktop',
        logo: { alt: '', src: 'img/logo.png', width: 24, height: 24 },
        items: [
          // Drawn by src/theme/SearchBar.js.
          { type: 'search', position: 'left' },
          ...(demo.built ? [{ to: '/try', label: 'Try it', position: 'right' }] : []),
          ...(repository
            ? [
              { href: `${repository}/wiki`, label: 'Wiki', position: 'right' },
              { href: repository, label: 'GitHub', position: 'right' },
            ]
            : []),
        ],
      },
      footer: {
        copyright: 'LosOS Desktop is licensed AGPL-3.0-or-later.',
      },
      prism: {
        theme: prismTheme,
        darkTheme: prismTheme,
        additionalLanguages: ['nix', 'bash', 'yaml'],
      },
    }),
};
