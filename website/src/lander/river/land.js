// The country the river crosses: its coast lines, trees and stones, drawn
// as SVG text. The same "random" woods come out on every load.
import { brand, land, tone } from '../palette';

const { ground, ink, accent, stripe, line } = brand;

export function random(seed) {
  let n = seed;
  return () => {
    n = (n * 16807) % 2147483647;
    return n / 2147483647;
  };
}

/** A smooth path through points, always running straight down through each. */
export const curve = (points) =>
  points.slice(1).reduce((d, [x, y], i) => {
    const [px, py] = points[i];
    const half = (y + py) / 2;
    return `${d}C${px} ${half} ${x} ${half} ${x} ${y}`;
  }, `M${points[0][0]} ${points[0][1]}`);

/** A coast: a wavy line across the page at `y`. */
export function coast(width, y, height, rnd) {
  const count = Math.ceil(width / 130);
  const w = width / count;
  let d = `M0 ${y}`;
  for (let i = 0; i < count; i += 1) {
    d += `q${w / 2} ${(i % 2 ? -1 : 1) * height * (0.6 + rnd() * 0.8)} ${w} 0`;
  }
  return d;
}

const at = (x, y, s, shapes) => `<g transform="translate(${x} ${y}) scale(${s})">${shapes}</g>`;
const shadow = `fill="${ground}" opacity=".16"`;

const spruce = (x, y, s, [a, b]) =>
  at(x, y, s, `<path d="M4 8l34 14-30 6z" ${shadow}/><rect x="-3" width="6" height="12" fill="${ground}"/><path d="M0-62L20-26H10L25-4H-25L-10-26H-20Z" fill="${a}"/><path d="M0-62L20-26H10L25-4H0Z" fill="${b}"/>`);
const bush = (x, y, s, [a, b]) =>
  at(x, y, s, `<ellipse cx="12" cy="8" rx="30" ry="8" ${shadow}/><path d="M-26 4c-10-14 2-28 14-24 4-16 28-14 28 0 14-4 20 14 10 24z" fill="${a}"/><path d="M2 4c12-2 14-14 14-24 14-4 20 14 10 24z" fill="${b}"/>`);
const stone = (x, y, s, [a, b]) =>
  at(x, y, s, `<path d="M-24 6l8-22 18-8 20 12 4 18z" fill="${a}"/><path d="M2-24l20 12 4 18H6z" fill="${b}"/>`);

const pair = (from, to, t, darker = 0.22) => [tone(from, to, t), tone(tone(from, to, t), ground, darker)];
const leaf = {
  shoreBush: pair(accent, ground, 0.12),
  pale: pair(ink, accent, 0.12, 0.12),
  meadowBush: pair(accent, ink, 0.18),
  meadowTree: pair(accent, ground, 0.34),
  nightTree: pair(ground, accent, 0.36),
  nightStone: pair(line, accent, 0.18),
  dawnTree: pair(accent, ground, 0.2),
  dawnStone: pair(ink, stripe, 0.25, 0.14),
};

/** What grows on each stretch: which plant, how often, and how large. */
const growth = {
  shore: [0.7, bush, leaf.shoreBush, stone, leaf.pale],
  meadow: [0.5, bush, leaf.meadowBush, spruce, leaf.meadowTree],
  wood: [0.86, spruce, leaf.nightTree, stone, leaf.nightStone],
  dawn: [0.7, spruce, leaf.dawnTree, stone, leaf.dawnStone],
};

export function plant(kind, x, y, size, rnd) {
  const [share, often, oftenLeaf, seldom, seldomLeaf] = growth[kind];
  return rnd() < share ? often(x, y, size * 1.1, oftenLeaf) : seldom(x, y, size, seldomLeaf);
}

export const grows = (kind) => kind in growth;

/** One stretch's ground, from its top down to the foot of the map. */
export function stretch({ kind, y, first }, width, height, rnd) {
  if (first) return `<rect width="${width}" height="${height}" fill="${land[kind]}"/>`;
  const fill = (d, colour) => `<path d="${d}V${height}H0Z" fill="${colour}"/>`;
  if (kind !== 'shore') return fill(coast(width, y, 46, rnd), land[kind]);
  return (
    fill(coast(width, y - 26, 40, rnd), stripe) +
    fill(coast(width, y, 40, rnd), land.beach) +
    fill(coast(width, y + 60, 30, rnd), land.shore)
  );
}

/** Swell on the open sea above `bottom`. */
export function swell(width, bottom, rnd) {
  let d = '';
  for (let i = 0; i < (width * bottom) / 26000; i += 1) {
    const [x, y, l] = [rnd() * width, bottom * (0.05 + rnd() * 0.88), 24 + rnd() * 46];
    d += `<path d="M${x} ${y}q${l / 4}-9 ${l / 2} 0t${l / 2} 0" fill="none" stroke="${stripe}" stroke-width="2.5" stroke-linecap="round" opacity="${0.12 + rnd() * 0.22}"/>`;
  }
  return d;
}
