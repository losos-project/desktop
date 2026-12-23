// Where the woods, the stones and the swell are. A place is in hundredths of
// its stretch, so it moves with the page's size as the river does; four sets,
// each for its own range of widths, keep them as dense in any window.
import { clamp } from '../ease';
import { across, course } from './course';
import { grows, plant, plants, random, wave, waves } from './land';

/** The sets: the window each is planned for, and the narrowest that shows it. */
const windows = {
  phone: { width: 390, height: 844, least: 350 },
  small: { width: 930, height: 800, least: 770 },
  wide: { width: 1300, height: 800, least: 1120 },
  widest: { width: 1760, height: 950, least: 1510 },
};
const room = { fork: 1.75, weir: 1.3, spring: 1.35 };
const order = ['sea', 'shore', 'weir', 'tunnel', 'fork', 'spring'];

const riverAt = (width) => clamp(width * 0.185, 118, 250);

/** The river's middle within one stretch, as [x, y] in pixels. */
function water(work, width, high, phone) {
  const reaches = course[phone ? 'phone' : 'wide'];
  const px = ([vh, more]) => (vh / 100) * high + more;
  const size = ((phone ? 74 : 130) / 100) * high;
  const points = [];
  const bend = ({ x, y }, down = 0) => {
    const [a, b] = [px(y[0]) + down, px(y[1]) + down];
    for (let i = 0; i <= 24; i += 1) {
      points.push([((x[0] + (x[1] - x[0]) * across(i / 24)) / 100) * width, a + ((b - a) * i) / 24]);
    }
  };
  const own = reaches[work].back ?? reaches[work].into;
  const next = reaches[order[order.indexOf(work) + 1]];
  bend(own);
  for (let y = px(own.y[1]); y < size * (work === 'spring' ? 0.62 : work === 'weir' ? 1.1 : 0.75); y += 20) {
    points.push([(own.x[1] / 100) * width, y]);
  }
  if (next && work !== 'weir') bend(next.into, size);
  return points;
}

function wood(kind, work, name) {
  const { width, height, least } = windows[name];
  const phone = name === 'phone';
  const size = ((phone ? 74 : 130) / 100) * height;
  const rivers = [width, least].map((w) => [w, riverAt(w) * (room[work] ?? 0.72), water(work, w, height, phone)]);
  const rnd = random(work.length * 97 + width);
  const onLeft = work === 'shore' || work === 'fork';
  const grown = [];
  for (let i = 0; i < (width * size) / (phone ? 8000 : 12000); i += 1) {
    const [x, y, id] = [rnd(), (70 + rnd() * (size - 90)) / size, plant(kind, rnd)];
    const words = !phone && Math.abs(y - 0.5) < 0.2 && (onLeft ? x < 0.43 : x > 0.55);
    const wet = rivers.some(([w, wide, path]) =>
      path.some(([px, py]) => Math.abs(py - y * size) < 60 && Math.abs(px - x * w) < wide));
    // The spring's pool is as wide below the river's end as above it.
    const pool = work === 'spring' && rivers.some(([w, , path]) =>
      Math.hypot(path.at(-1)[0] - x * w, (0.62 - y) * size) < riverAt(w) * 1.25);
    const near = grown.some((g) => Math.hypot((g.x - x) * width, (g.y - y) * size) < 46);
    if (!words && !wet && !pool && !near) grown.push({ x, y, id });
  }
  return grown.sort((a, b) => a.y - b.y);
}

function sea(name) {
  const { width, height } = windows[name];
  const rnd = random(width);
  return Array.from({ length: (width * height * 1.18) / 26000 }, () => ({
    x: rnd(), y: 0.05 + rnd() * 0.88, id: wave(rnd), opacity: 0.12 + rnd() * 0.22,
  }));
}

const use = ({ x, y, id, opacity }) =>
  `<use href="#${id}" x="${(x * 100).toFixed(1)}%" y="${(y * 100).toFixed(1)}%"${opacity ? ` opacity="${opacity.toFixed(2)}"` : ''}/>`;

/** A stretch's drawings to point at, and its four sets by name. */
export function scenery(kind, work) {
  const set = work === 'sea' ? sea : grows(kind) && ((name) => wood(kind, work, name));
  if (!set) return undefined;
  return {
    shapes: work === 'sea' ? waves : plants(kind),
    sets: Object.fromEntries(Object.keys(windows).map((name) => [name, set(name).map(use).join('')])),
  };
}
