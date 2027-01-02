// How well a page matches what was typed, by the rules of derisk's search
// (derisk-shell's palette/score.rs): every word has to be found, a match in
// the title counts double, and one at the start of a word more than one inside.
// The browser and the function in tools/wiki-search both use this.

const most = 40;

/** Scores `word` where it is written out in `text`, or gives 0. */
function written(text, word) {
  let best = 0;
  for (let at = text.indexOf(word); at >= 0; at = text.indexOf(word, at + 1)) {
    const start = at === 0 ? 60 : /[\p{L}\p{N}]/u.test(text[at - 1]) ? 0 : 40;
    best = Math.max(best, 100 + 10 * word.length + start - Math.min(at, 90));
  }
  return best;
}

/** Scores the letters of `word` found in order in `text`, or gives 0. */
function scattered(text, word) {
  let score = 0;
  let last = -2;
  for (const letter of word) {
    const at = text.indexOf(letter, Math.max(last + 1, 0));
    if (at < 0) return 0;
    score += 4 + (at === last + 1 ? 8 : 0) + (at === 0 || /[^\p{L}\p{N}]/u.test(text[at - 1]) ? 10 : 0);
    last = at;
  }
  return score;
}

/** What is around `word` in the line of `part` that has it. */
function said(part, word) {
  const line = part.lines.find((text) => text.toLowerCase().includes(word)) ?? part.lines[0] ?? '';
  const at = Math.max(line.toLowerCase().indexOf(word), 0);
  const from = at > 40 ? line.indexOf(' ', at - 30) + 1 : 0;
  return `${from > 0 ? '…' : ''}${line.slice(from, from + 160)}`;
}

/** The part of the page that has the most of `words`, and what it says. */
function best(page, words) {
  let found = { score: -1 };
  for (const part of page.parts) {
    const heading = (part.heading ?? '').toLowerCase();
    const text = part.lines.join('\n').toLowerCase();
    const scores = words.map((word) => Math.max(written(heading, word), text.includes(word) ? 60 + 10 * word.length : 0));
    const score = scores.reduce((sum, one) => sum + one, 0);
    if (score > found.score) found = { score, part, word: words.find((word) => text.includes(word)) ?? '' };
  }
  return found;
}

function match(page, words) {
  const title = page.title.toLowerCase();
  const named = words.map((word) => 2 * written(title, word));
  const section = page.section.toLowerCase();
  const texts = page.parts.map((part) => `${part.heading ?? ''}\n${part.lines.join('\n')}`.toLowerCase());
  const scores = words.map((word, at) =>
    Math.max(named[at], written(section, word) / 2, texts.some((text) => text.includes(word)) ? 60 + 10 * word.length : 0),
  );
  if (scores.includes(0)) return undefined;
  const score = scores.reduce((sum, one) => sum + one, 0);
  if (!named.includes(0)) return { score, title: page.title, to: page.to, detail: said(page.parts[0], '') };
  const { part, word, score: here } = best(page, words);
  const detail = [part.heading, said(part, word)].filter(Boolean).join(' · ');
  return { score: score + here / 10, title: page.title, to: part.anchor ? `${page.to}#${part.anchor}` : page.to, detail };
}

/** The pages that match `query` under their sections, the best section first. */
export function find(pages, query) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  let hits = pages.map((page) => ({ section: page.section, ...match(page, words) })).filter((hit) => hit.score);
  if (hits.length === 0) {
    const letters = words.join('');
    hits = pages.map((page) => ({
      section: page.section,
      score: scattered(page.title.toLowerCase(), letters),
      title: page.title,
      to: page.to,
      detail: said(page.parts[0], ''),
    })).filter((hit) => hit.score);
  }
  hits.sort((one, other) => other.score - one.score);
  const sections = new Map();
  for (const hit of hits.slice(0, most)) {
    sections.set(hit.section, [...(sections.get(hit.section) ?? []), hit]);
  }
  return [...sections].map(([label, found]) => ({ label, pages: found }));
}
