// The search: what it looks through (search-index.js) and how it ranks what
// it finds (src/search/find.js).
import assert from 'node:assert/strict';
import test from 'node:test';

import index from '../search-index.js';
import { find } from '../src/search/find.js';

const page = (section, title, to, markdown) => ({ section, title, to, parts: index.parts(markdown) });
const pages = [
  page('The system', 'Secure Boot', '/secure-boot', '# Secure Boot\n\nA signed release starts.\n'),
  page('The system', 'The installer', '/installer', '# The installer\n\nIt copies.\n\n## Firmware\n\nTurn Secure Boot on\nin the menu.\n'),
  page('Desktop', 'Files', '/files', '# Files\n\nFolders and a `LOSOS_SECRET`.\n'),
];
const titles = (query) => find(pages, query).flatMap((section) => section.pages.map((one) => one.title));

test('a page is split at its headings, with the anchors of the site', () => {
  const parts = index.parts('# T\n\nOne\nline, [a link](x.md#y) and `SOME_NAME`.\n\n- first\n- _second_\n\n## Use `nix build`\n\n| A | B |\n| - | - |\n| 1 | 2 |\n\n```bash\n# not a heading\n```\n');
  assert.deepEqual(parts, [
    { lines: ['One line, a link and SOME_NAME.', 'first', 'second'] },
    { heading: 'Use nix build', anchor: 'use-nix-build', lines: ['A, B', '1, 2', '# not a heading'] },
  ]);
});

test('a checklist says what is done, and a comment is left out', () => {
  const parts = index.parts('# T\n\n<!-- one -->\n<!-- two\nlines -->\n- [x] Boots\n- [ ] Flies\n  high\n\n```\n<!-- shown -->\n```\n');
  assert.deepEqual(parts, [{ lines: ['Done: Boots', 'Open: Flies high', '<!-- shown -->'] }]);
});

test('a title comes before a text, and every word has to be there', () => {
  assert.deepEqual(titles('secure boot'), ['Secure Boot', 'The installer']);
  assert.deepEqual(titles('secure menu'), ['The installer']);
  assert.deepEqual(titles('secure nothing'), []);
  assert.deepEqual(titles('   '), []);
});

test('what is found in a text leads to its heading and says the line', () => {
  const [{ label, pages: [found] }] = find(pages, 'menu');
  assert.equal(label, 'The system');
  assert.equal(found.to, '/installer#firmware');
  assert.equal(found.detail, 'Firmware · Turn Secure Boot on in the menu.');
});

test('letters in order find a title when nothing is written so', () => {
  assert.deepEqual(titles('scrbt'), ['Secure Boot']);
});
