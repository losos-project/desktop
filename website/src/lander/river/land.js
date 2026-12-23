// The country the river crosses: its coast lines, trees and stones, drawn
// as SVG text. The same "random" country comes out of every build.
import { brand, tone } from '../palette';

const { ground, ink, accent, stripe, line } = brand;

export function random(seed) {
  let n = seed;
  return () => {
    n = (n * 16807) % 2147483647;
    return n / 2147483647;
  };
}

/** How wide a coast or a ridge is drawn; a narrower page shows part of it. */
export const span = 2600;

/** A coast: a wavy line from the left edge, `height` high, along y = 0. */
export function coast(height, seed) {
  const [rnd, count] = [random(seed), span / 130];
  let d = 'M0 0';
  for (let i = 0; i < count; i += 1) {
    d += `q65 ${((i % 2 ? -1 : 1) * height * (0.6 + rnd() * 0.8)).toFixed(1)} 130 0`;
  }
  return d;
}

/** A mountain ridge about x = 0, flat for `clear` to each side of it. */
export function ridge(height, every, seed, clear = 0) {
  const [rnd, half] = [random(seed), Math.ceil(span / every)];
  let d = `M${-half * every} 0`;
  for (let i = -half; i < half; i += 1) {
    const x = (i + 0.5) * every;
    const flat = Math.abs(x) < clear + every / 2;
    const [peak, dip] = flat ? [0, 0] : [height * (0.5 + rnd()), height * rnd() * 0.3];
    d += `L${x} ${(-peak).toFixed(1)}L${x + every / 2} ${(-dip).toFixed(1)}`;
  }
  return d;
}

const shadow = `fill="${ground}" opacity=".16"`;
const spruce = ([a, b]) =>
  `<path d="M4 8l34 14-30 6z" ${shadow}/><rect x="-3" width="6" height="12" fill="${ground}"/><path d="M0-62L20-26H10L25-4H-25L-10-26H-20Z" fill="${a}"/><path d="M0-62L20-26H10L25-4H0Z" fill="${b}"/>`;
const bush = ([a, b]) =>
  `<ellipse cx="12" cy="8" rx="30" ry="8" ${shadow}/><path d="M-26 4c-10-14 2-28 14-24 4-16 28-14 28 0 14-4 20 14 10 24z" fill="${a}"/><path d="M2 4c12-2 14-14 14-24 14-4 20 14 10 24z" fill="${b}"/>`;
const stone = ([a, b]) =>
  `<path d="M-24 6l8-22 18-8 20 12 4 18z" fill="${a}"/><path d="M2-24l20 12 4 18H6z" fill="${b}"/>`;

const pair = (from, to, t, darker = 0.22) => [tone(from, to, t), tone(tone(from, to, t), ground, darker)];

/** What grows on each stretch: how often the first plant, and both. */
const growth = {
  shore: [0.7, bush(pair(accent, ground, 0.12)), stone(pair(ink, accent, 0.12, 0.12))],
  meadow: [0.5, bush(pair(accent, ink, 0.18)), spruce(pair(accent, ground, 0.34))],
  wood: [0.86, spruce(pair(ground, accent, 0.36)), stone(pair(line, accent, 0.18))],
  dawn: [0.7, spruce(pair(accent, ground, 0.2)), stone(pair(ink, stripe, 0.25, 0.14))],
};

export const grows = (kind) => kind in growth;

const sizes = [0.75, 0.95, 1.15, 1.35];

/** Every plant of a stretch in every size, for <use> to point at. */
export const plants = (kind) =>
  growth[kind].slice(1).flatMap((shapes, which) => sizes.map((size, i) =>
    `<g id="losos-${kind}-${which}${i}" transform="scale(${size * (which ? 1 : 1.1)})">${shapes}</g>`)).join('');

/** One plant's name, picked at random. */
export const plant = (kind, rnd) =>
  `losos-${kind}-${rnd() < growth[kind][0] ? 0 : 1}${Math.floor(rnd() * sizes.length)}`;

const swells = [26, 38, 52, 66];

/** The swell on the open sea, in every length. */
export const waves = swells.map((l, i) =>
  `<path id="losos-swell-${i}" d="M0 0q${l / 4}-9 ${l / 2} 0t${l / 2} 0" fill="none" stroke="${stripe}" stroke-width="2.5" stroke-linecap="round"/>`).join('');

export const wave = (rnd) => `losos-swell-${Math.floor(rnd() * swells.length)}`;

