// Turns a scene into CSS. A scene is a function from a number, such as how
// far the page has been scrolled, to the styles of the things in it. It is
// run once for every thousandth of the way, and each number in those styles
// becomes a calc() that draws the same line from the custom property that
// holds the number, `by`. The page then moves without any script.
const count = 1000;
const numbers = /-?\d+(?:\.\d+)?(?:e-?\d+)?/g;

const rgb = (text) =>
  text.replace(/#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/gi, (_, ...hex) =>
    `rgb(${hex.slice(0, 3).map((v) => parseInt(v, 16)).join(' ')})`);

const short = (v, digits) => String(Number(v.toFixed(digits)));

/** The points of a line that a straight run between them cannot stand in for. */
function corners(line, slack) {
  const keep = [0, line.length - 1];
  const split = (a, b) => {
    let [worst, at] = [slack, 0];
    for (let i = a + 1; i < b; i += 1) {
      const off = Math.abs(line[i] - line[a] - ((line[b] - line[a]) * (i - a)) / (b - a));
      if (off > worst) [worst, at] = [off, i];
    }
    if (!at) return;
    keep.push(at);
    split(a, at);
    split(at, b);
  };
  split(0, line.length - 1);
  return keep.sort((a, b) => a - b);
}

/** One number as it changes along `by`: what it starts as, and each run since. */
function expression(line, by, [from, to]) {
  const range = Math.max(...line) - Math.min(...line);
  const digits = range > 20 ? 2 : 4;
  if (range < 10 ** -digits) return short(line[0], digits);
  // A colour comes in whole steps, which are not worth following one by one.
  const steps = range > 1 && line.every(Number.isInteger) ? 1 : 0;
  const points = corners(line, Math.max(range * 0.004, steps));
  const each = (to - from) / count;
  const runs = points.slice(1).map((b, i) => {
    const a = points[i];
    const more = short(line[b] - line[a], digits);
    if (Number(more) === 0) return '';
    return ` + ${more}*clamp(0,(var(${by}) - ${short(from + a * each, 3)})*${short(1 / ((b - a) * each), 4)},1)`;
  });
  return `calc(${short(line[0], digits)}${runs.join('')})`;
}

/** A style's value, given at every step, as one value that follows `by`. */
export function follow(values, by = '--q', range = [0, 1]) {
  const texts = values.map((v) => rgb(String(v)));
  const shape = texts[0].replace(numbers, '#');
  if (texts.some((t) => t.replace(numbers, '#') !== shape)) throw new Error(`"${shape}" changes shape as it moves`);
  const rows = texts.map((t) => (t.match(numbers) ?? []).map(Number));
  let i = 0;
  // An angle or a length is its number times one of its unit.
  return shape.replace(/#([a-z%]*)/g, (_, unit) => {
    const column = i;
    i += 1;
    const value = expression(rows.map((r) => r[column]), by, range);
    if (!unit) return value;
    return value.startsWith('calc') ? `calc(${value.slice(4)}*1${unit})` : `${value}${unit}`;
  });
}

/** The rules for everything `scene(number)` names, found by its data-draw. */
export function bake(scene, by = '--q', range = [0, 1]) {
  const [from, to] = range;
  const frames = Array.from({ length: count + 1 }, (_, i) => scene(from + ((to - from) * i) / count));
  return Object.keys(frames[0]).map((name) => {
    const styles = Object.keys(frames[0][name]).map(
      (key) => `${key}:${follow(frames.map((f) => f[name][key]), by, range)}`,
    );
    return `[data-draw="${name}"]{${styles.join(';')}}`;
  }).join('\n');
}

/** Rules for those who asked their system for less motion. */
export const forStill = (css) => `@media (prefers-reduced-motion:reduce){${css}}`;
