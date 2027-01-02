// The desk's scroll: the desktop is lifted apart sheet by sheet, put back
// together onto the monitor, and the day goes by around it. The scene is
// drawn from numbers desk.module.css works out: `--hour`, the hour being
// rested at and how far time has run on to the next, `--minute`, the minute of
// the day that makes it, and `--spot`, how far the page has been scrolled.
// Sizes that depend on the window are the custom properties there.
import { bake, forStill } from '../bake';
import { clamp, mix, ramp, step } from '../ease';
import { hours, light, minuteAt, seated, wordsAt } from './hours';
import { roomAt } from './room';

// The camera at each hour over the sheets: how far it leans and turns, how
// far apart they are, and which it looks at (4 the desktop, 0 the hardware).
const flat = { lean: 0, turn: 0, gap: 0, see: 4, zoom: 1 };
const cameras = [
  flat,
  { lean: 58, turn: -35, gap: 150, see: 3.6, zoom: 0.94 },
  { lean: 52, turn: -22, gap: 270, see: 3, zoom: 0.92 },
  { lean: 54, turn: -46, gap: 270, see: 2, zoom: 0.92 },
  { lean: 60, turn: -28, gap: 250, see: 0.7, zoom: 0.94 },
  flat,
];

function sheetsAt(hour, on) {
  const [a, b] = [cameras[hour] ?? flat, cameras[hour + 1] ?? flat];
  const at = (key) => mix(a[key], b[key], on);
  const down = hour >= seated ? 1 : Number(hour === seated - 1) && step(on, 0.35, 1);
  const between = (key) => `calc(var(--open-${key})*${1 - down} + var(--dock-${key})*${down})`;
  const [gap, see] = [at('gap'), at('see')];
  const sheet = (i) => {
    // Sheets above the one being looked at thin out so it can be read.
    const over = clamp((i - see - 0.45) * 1.8) * 0.94;
    const under = clamp((see - i - 0.6) * 0.8) * 0.7;
    const covered = gap < 1 && i < 4;
    return {
      transform: `translateZ(${i * gap + i * 0.6}px)`,
      opacity: covered ? 0 : 1 - ramp(gap, 170, 260) * Math.max(over, under),
    };
  };
  return {
    sheets: {
      transform: `translate(${between('x')},${between('y')}) scale(calc(${between('s')}*${at('zoom')})) rotateX(${at('lean')}deg) rotateZ(calc(${at('turn')}deg + var(--drift)*${Number(at('gap') > 0)})) translateZ(${-see * gap}px)`,
      opacity: Number(hour < seated),
    },
    ...Object.fromEntries([0, 1, 2, 3, 4].map((i) => [`sheet-${i}`, sheet(i)])),
  };
}

const screens = ['tiled', 'palette', 'store', 'shot', 'game'];

/** What the monitor shows: one screen an hour, the last left on for the night. */
const screensAt = (hour, on) =>
  Object.fromEntries(screens.map((name, i) => {
    const next = Number(i + seated === hour + 1 && hour >= seated) && step(on, 0.35, 0.75);
    return [`screen-${name}`, { opacity: i + seated === Math.min(hour, hours.length - 2) ? 1 : next }];
  }));

function hourAt(now) {
  const hour = Math.floor(now);
  const on = now - hour;
  const rise = hour >= seated ? 1 : Number(hour === seated - 1) && step(on, 0.1, 0.9);
  return {
    view: { '--minute': minuteAt(now) },
    room: {
      transform: `translate(var(--right),${(1 - rise) * 105}%) scale(var(--scale))`,
      opacity: Number(rise > 0),
    },
    ...sheetsAt(hour, on),
    ...screensAt(hour, on),
  };
}

function minutesAt(minute) {
  const t = ramp(minute, 1040, 1300);
  const leap = Math.sin(t * 9);
  return {
    wall: { background: light('wall', minute) },
    words: { color: wordsAt(minute) },
    'game-fish': {
      transform: `translate(${60 + t * 260}px,${190 - Math.abs(leap) * 130}px) rotate(${-Math.cos(t * 9) * 30 * Math.sign(leap || 1)}deg)`,
    },
    'game-sea': { transform: `translateX(${-t * 480}px)` },
    ...roomAt(minute),
  };
}

/** The screenshot that was shared covers the terminal from the top down, while its hour rests. */
const sharedAt = (spot) => ({ covered: { 'clip-path': `inset(0 0 ${100 - 100 * ramp(spot, 8.02, 8.32)}% 0)` } });

export const deskMoves = [
  bake(hourAt, '--hour', [0, hours.length - 1]),
  bake(minutesAt, '--minute', [hours[0].at, hours.at(-1).at]),
  bake(sharedAt, '--spot', [0, hours.length - 1]),
  // The game stands still in the middle of a leap.
  forStill('[data-draw=game-fish]{transform:translate(190px,63px) rotate(6deg)}[data-draw=game-sea]{transform:translateX(-240px)}[data-draw=tail]{transform:none}[data-draw=covered]{clip-path:none}'),
].join('\n');
