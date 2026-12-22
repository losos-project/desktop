// The desk's scroll: the desktop is lifted apart sheet by sheet, put back
// together onto the monitor, and the day goes by around it.
import { clamp, fade, follow, held, mix, prefersStill, ramp, step, swim } from '../scroll';
import { clock, light, moment, seated, wordsAt } from './hours';
import { drawRoom } from './room';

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
// The monitor's glass within the room, and the sheets' own size.
const glass = { x: 250, y: 330, w: 520, h: 325 };
const room = { w: 900, h: 760 };
const sheet = { w: 1000, h: 625 };

/** Where the room and the sheets stand in a window of this size. */
function layout(width, height) {
  const phone = width <= 820;
  const scale = phone
    ? Math.max(0.3, Math.min(width / 860, (height * 0.95 - width * 0.25 - 220) / 720))
    : Math.min((width * 0.6) / room.w, (height - 20) / room.h);
  const right = phone ? 14 - Math.max(0, width - 860 * scale) / 2 : -width * 0.02;
  const dock = {
    x: width / 2 + right - (room.w - glass.x - glass.w / 2) * scale,
    y: height / 2 - (room.h - glass.y - glass.h / 2) * scale,
    s: (glass.w * scale) / sheet.w,
  };
  const open = phone
    ? { x: 0, y: height * 0.2, s: Math.min(width - 40, height * 0.42) / sheet.w }
    : { x: width * 0.19, y: 0, s: Math.min((width * 0.52) / sheet.w, (height - 60) / 720) };
  return { scale, right, dock, open };
}

function sheets(scene, layers) {
  return (spot, hour, on, { dock, open }) => {
    const [a, b] = [cameras[hour], cameras[hour + 1] ?? flat];
    if (hour >= seated) return fade(scene, 0);
    const at = (key) => mix(a[key], b[key], on);
    // The camera never quite stands still while the page moves.
    const drift = at('gap') ? (spot - hour) * 5 : 0;
    const down = hour === seated - 1 ? step(on, 0.35, 1) : 0;
    const [x, y, s] = ['x', 'y', 's'].map((k) => mix(open[k], dock[k], down));
    const [gap, see] = [at('gap'), at('see')];
    scene.style.transform = `translate(${x}px,${y}px) scale(${s * at('zoom')}) rotateX(${at('lean')}deg) rotateZ(${at('turn') + drift}deg) translateZ(${-see * gap}px)`;
    layers.forEach((el, i) => {
      el.style.transform = `translateZ(${i * gap + i * 0.6}px)`;
      // Sheets above the one being looked at thin out so it can be read.
      const over = clamp((i - see - 0.45) * 1.8) * 0.94;
      const under = clamp((see - i - 0.6) * 0.8) * 0.7;
      el.style.opacity = 1 - ramp(gap, 170, 260) * Math.max(over, under);
      el.style.visibility = gap < 1 && i < 4 ? 'hidden' : 'visible';
    });
    return fade(scene, 1);
  };
}

/** What the monitor shows: one screen an hour, and the screenshot's cover. */
function monitor(screens, still) {
  const [shot, game] = ['shot', 'game'].map((n) => screens.find((s) => s.dataset.screen === n));
  const secrets = [...shot.querySelectorAll('[data-secret]')];
  const [fish, sea] = ['fish', 'sea'].map((n) => game.querySelector(`[data-${n}]`));
  return (spot, hour, on, minute) => {
    screens.forEach((el, i) => {
      const k = i + seated;
      if (k === hour) fade(el, 1);
      else fade(el, k === hour + 1 && hour >= seated ? step(on, 0.35, 0.75) : 0);
    });
    const scan = still ? 1 : ramp(spot, 7.86, 8.36);
    secrets.forEach((el, i) => el.style.setProperty('--cover', step(scan, (i / secrets.length) * 0.88, (i / secrets.length) * 0.88 + 0.12)));
    const t = still ? 0.5 : ramp(minute, 1040, 1300);
    const leap = Math.sin(t * 9);
    fish.style.transform = `translate(${60 + t * 260}px,${190 - Math.abs(leap) * 130}px) rotate(${-Math.cos(t * 9) * 30 * Math.sign(leap || 1)}deg)`;
    sea.style.transform = `translateX(${-t * 480}px)`;
  };
}

export function deskScene(track, signal) {
  const one = (name) => track.querySelector(`[data-${name}]`);
  const [pin, scene, place, time, words] = ['pin', 'scene', 'room', 'clock', 'words'].map(one);
  const still = prefersStill();
  const paint = drawRoom(...place.querySelectorAll('svg'));
  const lift = sheets(scene, [...scene.children]);
  const show = monitor([...track.querySelectorAll('[data-screen]')], still);
  const captions = [...track.querySelectorAll('[data-hour]')];
  swim([one('fish')], signal);

  follow(() => held(track, pin), (progress) => {
    // Each hour rests, then time runs on to the next.
    const { spot, hour, on, minute } = moment(progress, (t) => (still ? Number(t > 0.5) : step(t, 0.42, 0.98)));
    const fit = layout(pin.clientWidth, pin.clientHeight);
    lift(spot, hour, on, fit);
    const rise = hour >= seated ? 1 : hour === seated - 1 ? step(on, 0.1, 0.9) : 0;
    place.style.transform = `translate(${fit.right}px,${(1 - rise) * 105}%) scale(${fit.scale})`;
    place.style.visibility = rise ? 'visible' : 'hidden';
    paint(minute);
    show(spot, hour, on, minute);
    pin.style.background = light('wall', minute);
    words.style.color = wordsAt(minute);
    time.textContent = clock(minute);
    captions.forEach((el, i) => {
      const [out, in_] = [step(on, 0, 0.35), step(on, 0.6, 1)];
      const shown = i === hour ? 1 - out : Number(i === hour + 1) * in_;
      fade(el, shown);
      el.style.transform = `translateY(${i === hour ? -out * 24 : (1 - in_) * 24}px)`;
    });
  }, signal, 0.12);
}
