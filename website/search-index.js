// What the search looks through: every page of ../docs, with its section in
// the sidebar, its title, and its text under each heading. The site's own
// search (src/search/Palette.js) loads it when it is opened. The built site
// also has it as search-index.json, with the names of its style sheets, for
// the function that answers without JavaScript (tools/wiki-search).

const fs = require('node:fs');
const path = require('node:path');
const { createSlugger } = require('@docusaurus/utils');
const { text } = require('./offline-sections.js');

const docs = path.join(__dirname, '..', 'docs');

// A line as a reader sees it, without the marks that lay it out. A name such
// as SIGNED_RELEASE_DB keeps its underscores.
const line = (markdown) =>
  markdown
    .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/(?<!\w)_([^_]+)_(?!\w)/g, '$1')
    .replace(/[`*]/g, '')
    .replace(/^\s*(>\s*)*(\[![A-Z]+\])?/, '')
    .replace(/^\s*([-+*]|\d+\.)\s+/, '')
    .replace(/^\[([ x])\] /, (box, mark) => (mark === 'x' ? 'Done: ' : 'Open: '))
    .replace(/^\|?[\s:|-]+\|?$/, '')
    .replace(/^\s*\|\s*|\s*\|\s*$/g, '')
    .replace(/\s+\|\s+/g, ', ')
    .trim();

/** The parts of a page: what is before its first heading, then each heading's. */
function parts(markdown) {
  const slugger = createSlugger();
  const found = [{ lines: [] }];
  let fenced = false;
  let ended = true;
  let hidden = false;
  for (const row of markdown.split('\n')) {
    // A comment is on lines of its own, and no reader sees it.
    if (!fenced && row.startsWith('<!--')) hidden = true;
    if (hidden) {
      hidden = !row.includes('-->');
      continue;
    }
    const fence = /^\s*(```|~~~)/.test(row);
    if (fence) fenced = !fenced;
    const heading = !fenced && row.match(/^(#{1,6}) (.+?)\s*#*\s*$/);
    if (heading && heading[1] !== '#') {
      found.push({ heading: text(heading[2]), anchor: slugger.slug(text(heading[2])), lines: [] });
    }
    const said = fence || heading ? '' : fenced ? row.trim() : line(row);
    const { lines } = found.at(-1);
    // The lines of a paragraph are one; an item of a list and a row of a
    // table are their own.
    if (said && (ended || fenced || /^\s*([-+*|]|\d+\.)/.test(row))) lines.push(said);
    else if (said) lines.push(`${lines.pop()} ${said}`);
    ended = !said;
  }
  return found;
}

function pages() {
  const sections = require('./sidebars.js').docs;
  return sections.flatMap(({ label, items }) =>
    items.map((id) => {
      const markdown = fs.readFileSync(path.join(docs, `${id}.md`), 'utf8');
      const title = markdown.match(/^# (.+)$/m)[1].trim();
      return { section: label, title, to: id === 'index' ? '/overview' : `/${id}`, parts: parts(markdown) };
    }),
  );
}

module.exports = ({ baseUrl }) => ({
  name: 'search-index',
  async contentLoaded({ actions }) {
    await actions.createData('pages.json', pages());
  },
  async postBuild({ outDir }) {
    if (process.env.DOCS_OFFLINE) return;
    const css = fs.readdirSync(path.join(outDir, 'assets', 'css')).filter((file) => file.endsWith('.css'));
    const index = { styles: css.map((file) => `${baseUrl}assets/css/${file}`), pages: pages() };
    fs.writeFileSync(path.join(outDir, 'search-index.json'), JSON.stringify(index));
  },
});

module.exports.parts = parts;
