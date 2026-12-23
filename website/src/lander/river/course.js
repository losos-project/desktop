// The river's course, once for a wide window and once for a phone. Every
// stretch of land is crossed by up to four reaches: `into` curves in from the
// stretch above, `beside` runs past the words on a phone, `back` curves back
// under them and `run` goes straight down past what stands in the water.
// Each is drawn in its own box (reach.module.css), so it follows the page's
// size without being measured. `x` is in hundredths of the page's width and
// a height is [hundredths of the window's height, pixels].
import { follow } from '../bake';

const [left, middle, right] = [27.78, 50, 72.22];

export const course = {
  wide: {
    sea: { into: { x: [95, 70], y: [[0, -300], [85, 0]] } },
    shore: { into: { x: [70, right], y: [[-33, 0], [33.8, 0]] }, run: { y: [[33.8, 0], [32.5, 0]] } },
    weir: { into: { x: [right, left], y: [[-32.5, 0], [33.8, 0]] }, run: { y: [[33.8, 0], [0, -60]] } },
    tunnel: { into: { x: [95, left], y: [[0, -300], [0, 20]] }, run: { y: [[0, 20], [0, 40]] } },
    fork: { into: { x: [left, right], y: [[0, -40], [33.8, 0]] }, run: { y: [[33.8, 0], [32.5, 0]] } },
    spring: { into: { x: [right, left], y: [[-32.5, 0], [31.2, 0]] }, run: { y: [[31.2, 0], [49.4, 0]] } },
  },
  phone: {
    sea: { into: { x: [70, 42], y: [[0, -300], [79, 0]], still: true } },
    shore: { into: { x: [42, 100], y: [[-33, 0], [2.75, 60]] }, back: { x: [100, middle], y: [[0, -20], [19.24, 0]] }, run: { y: [[19.24, 0], [18.5, 0]] } },
    weir: { into: { x: [middle, 100], y: [[-18.5, 0], [2.75, 60]] }, back: { x: [100, middle], y: [[0, -20], [19.24, 0]] }, run: { y: [[19.24, 0], [0, -60]] } },
    tunnel: { into: { x: [70, middle], y: [[0, -300], [0, 20]] }, run: { y: [[0, 20], [0, 40]] } },
    fork: { into: { x: [middle, 100], y: [[0, -40], [2.75, 60]] }, back: { x: [100, middle], y: [[0, -20], [19.24, 0]] }, run: { y: [[19.24, 0], [18.5, 0]] } },
    spring: { into: { x: [middle, 100], y: [[-18.5, 0], [4.5, 82]] }, back: { x: [100, middle], y: [[0, -20], [17.76, 0]] }, run: { y: [[17.76, 0], [28.12, 0]] } },
  },
};

const length = ([vh, px]) => `calc(${vh}vh + ${px}px)`;
// The reaches' ends are on whole pixels, or a hair of land shows between them.
const whole = ([vh, px]) => `(round(${vh}vh,1px) + ${px}px)`;
const between = ([a, b]) => [b[0] - a[0], b[1] - a[1]];

/** Where one reach's box is: a curve's by its ends, a straight run's by its top and foot. */
function box(kind, { x, y }) {
  if (!x) return `top:calc${whole(y[0])};bottom:calc${whole(y[1])}`;
  const [a, b] = x;
  return `top:calc${whole(y[0])};height:calc(${whole(y[1])} - ${whole(y[0])});left:${Math.min(a, b)}%;width:${Math.abs(b - a)}%;--way:${Math.sign(b - a)}`;
}

const boxes = (stretches) =>
  Object.entries(stretches).flatMap(([work, reaches]) => {
    const last = (reaches.back ?? reaches.into).x[1];
    const rules = Object.entries(reaches).map(([kind, reach]) => `[data-work=${work}] [data-reach=${kind}]{${box(kind, reach)}}`);
    const beside = reaches.back ? [`[data-work=${work}] [data-reach=beside]{top:calc${whole(reaches.into.y[1])}}`] : [];
    return [`[data-work=${work}]{--x:${last}%}`, ...rules, ...beside];
  }).join('');

/** The curves a river's salmon follows, in order: five, some of them unused. */
const curves = (stretches, works) =>
  works.flatMap((work, i) => (i ? [stretches[work].into, stretches[work].back] : [stretches[work].into]));

// A river's first curve, and off the sea the second, are met while the salmon
// still rises to its line, so where it is on them comes from its height, --y.
const met = (i, [top, foot], from = 0) =>
  `--at-${i}:clamp(0,tan(atan2(calc(var(--y) - ${from + top[0]}vh - ${top[1]}px),${length(between([top, foot]))})),1)`;

/** How far across, how slanted and which way up the salmon is, from its curves. */
function swimmer(stretches, works) {
  const [across, slant, roll] = [[stretches[works[0]].into.x[0]], [], [1]];
  let up = 1;
  curves(stretches, works).forEach((curve, i) => {
    if (!curve) return;
    const over = curve.x[1] - curve.x[0];
    across.push(`${over}*var(--went-${i + 1})`);
    slant.push(`tan(atan2(${over}vw,${length(between(curve.y))}))*var(--turn-${i + 1})`);
    // It keeps its back to the sky, unless the curve is next to none or it
    // is only met near its foot.
    const turned = Math.abs(over) > 5 && !curve.still ? Math.sign(over) : up;
    if (turned !== up) roll.push(`${turned - up}*clamp(0,(var(--at-${i + 1}) - 0.05)*999,1)`);
    up = turned;
  });
  return `--across:calc(${across.join(' + ')});--slant:calc(${slant.join(' + ')});--roll:calc(${roll.join(' + ')})`;
}

/** How far across a curve is at a point down it: the page's one curve. */
export function across(down) {
  let [a, b] = [0, 1];
  for (let i = 0; i < 30; i += 1) {
    const t = (a + b) / 2;
    if (1.5 * t - 1.5 * t * t + t ** 3 < down) a = t;
    else b = t;
  }
  return 3 * a * a - 2 * a ** 3;
}

const samples = (read) => Array.from({ length: 1001 }, (_, i) => read(i / 1000));
// The salmon is long, so it takes a curve's slant from a stretch of it.
const slant = (y) => {
  const reach = Math.max(1e-6, Math.min(0.08, y, 1 - y));
  return (across(y + reach) - across(y - reach)) / (2 * reach);
};

export function courseRules(rivers) {
  const curve = [1, 2, 3, 4, 5].map((i) =>
    `--went-${i}:${follow(samples(across), `--at-${i}`)};--turn-${i}:${follow(samples(slant), `--at-${i}`)}`);
  const at = (size) => boxes(course[size]) + Object.entries(rivers).map(([name, works]) => `[data-river=${name}] [data-swims]{${swimmer(course[size], works)}}`).join('')
    + `[data-swims]{${met(1, course[size].tunnel.into.y)}}[data-swims=sea]{${met(1, course[size].sea.into.y)};${met(2, course[size].shore.into.y, size === 'wide' ? 118 : 112)}}`;
  return `[data-swims]{${curve.join(';')}}${at('wide')}@media (max-width:760px){${at('phone')}}`;
}
