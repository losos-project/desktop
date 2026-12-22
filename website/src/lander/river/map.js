// Lays the river out under the page's own text: measures each stretch,
// runs the water past the words, and draws the map as two SVG layers, the
// land below the salmon and what it swims under above it.
import { clamp } from '../scroll';
import { coast, curve, grows, plant, random, stretch, swell } from './land';
import { channel, flow, mountain, pool, roe, signs, weir } from './works';

const steps = 900;

function boxes(main) {
  const from = main.getBoundingClientRect();
  const box = (el) => {
    const r = el.getBoundingClientRect();
    const [x, y] = [r.left - from.left, r.top - from.top];
    return { x, y, w: r.width, h: r.height, cx: x + r.width / 2, foot: y + r.height };
  };
  return [...main.querySelectorAll('section')].map((el, i) => ({
    ...box(el),
    kind: el.dataset.land,
    work: el.dataset.work,
    first: i === 0,
    words: box(el.querySelector('[data-words]')),
    scene: box(el.querySelector('[data-scene]')),
  }));
}

/** The points the river runs through, top to bottom. */
function course(stretches, width, height, phone) {
  const points = [[width * (phone ? 0.7 : 0.95), -300]];
  for (const { work, y, h, foot, words, scene } of stretches) {
    const down = (...ys) => points.push(...ys.map((v) => [scene.cx, v]));
    if (work === 'sea') points.push([width * (phone ? 0.42 : 0.7), scene.y + scene.h * 0.25]);
    else if (work === 'tunnel') down(y + 20, y + h * 0.6, foot - 40);
    else {
      if (phone) points.push([width, words.y + words.h * 0.25], [width, words.foot - 20]);
      if (work === 'spring') down(scene.y + scene.h * 0.24, scene.y + scene.h * 0.62);
      else down(scene.y + scene.h * 0.26, scene.y + scene.h * 0.75);
    }
  }
  const end = stretches.at(-1);
  if (end.work !== 'spring') points.push([end.scene.cx, height + 260]);
  return points;
}

/** The path as evenly spaced [x, y, length so far] samples. */
function sample(path) {
  const total = path.getTotalLength();
  return Array.from({ length: steps + 1 }, (_, i) => {
    const { x, y } = path.getPointAtLength((total * i) / steps);
    return [x, y, (total * i) / steps];
  });
}

const xAt = (samples, y) =>
  samples.reduce((a, b) => (Math.abs(b[1] - y) < Math.abs(a[1] - y) ? b : a))[0];

/** Woods and stones, clear of the water, the works and the words. */
function woods(stretches, samples, { width, river, phone }, rnd) {
  const room = { fork: 1.75, weir: 1.3, spring: 1.35 };
  const grown = [];
  const [endX, endY] = samples.at(-1);
  for (const { kind, work, y: top, h } of stretches.filter((s) => grows(s.kind))) {
    for (let i = 0; i < (width * h) / (phone ? 9000 : 15000); i += 1) {
      const [x, y, size] = [rnd() * width, top + 70 + rnd() * (h - 90), 0.7 + rnd() * 0.7];
      const wide = river * (room[work] ?? 0.72);
      const taken =
        stretches.some(({ words: t }) => x > t.x - 10 && x < t.x + t.w - (phone ? 40 : 0) && y > t.y - 30 && y < t.foot + 70) ||
        Math.hypot(x - endX, y - endY) < river * 1.25 ||
        samples.some((q) => Math.abs(q[1] - y) < 60 && Math.abs(q[0] - x) < wide) ||
        grown.some((g) => Math.hypot(g.x - x, g.y - y) < 46);
      if (!taken) grown.push({ x, y, svg: plant(kind, x, y, size, rnd) });
    }
  }
  return grown.sort((a, b) => a.y - b.y).map((g) => g.svg).join('');
}

/** Draws the river into its two layers and returns what moves in it. */
export function drawMap(main, below, above, { over, under }) {
  const [width, height] = [main.clientWidth, main.clientHeight];
  const phone = width <= 760;
  const river = clamp(width * 0.185, 118, 250);
  const rnd = random(7);
  for (const svg of [below, above]) svg.setAttribute('viewBox', `0 0 ${width} ${height}`);

  const stretches = boxes(main);
  const find = (work) => stretches.find((s) => s.work === work);
  const [sea, shore, fork, dam, spring, tunnel] = ['sea', 'shore', 'fork', 'weir', 'spring', 'tunnel'].map(find);
  const d = curve(course(stretches, width, height, phone));
  let svg = stretches.map((s) => stretch(s, width, height, rnd)).join('');

  // At the coast the river fades into the sea it came from.
  let mask = '';
  if (sea) {
    svg += swell(width, shore.y, rnd);
    svg += `<clipPath id="losos-land"><rect y="${shore.y - 60}" width="${width}" height="${height}"/></clipPath><linearGradient id="losos-tide" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="${shore.y - 40}" y2="${shore.y + 260}"><stop stop-color="#000"/><stop offset="1" stop-color="#fff"/></linearGradient><mask id="losos-mouth" maskUnits="userSpaceOnUse" x="0" y="0" width="${width}" height="${height}"><rect width="${width}" height="${height}" fill="url(#losos-tide)"/></mask>`;
    mask = 'mask="url(#losos-mouth)"';
  }
  let side = '';
  let board = '';
  if (fork) {
    const { cx, y, h } = fork.scene;
    const [top, foot, spread] = [y + h * 0.2, y + h * 0.78, river * (phone ? -1.15 : 1.1)];
    side = channel(cx, top, foot, spread);
    board = signs(cx, (top + foot) / 2, spread, river, phone);
  }
  svg += `<g ${sea ? 'clip-path="url(#losos-land)"' : ''}>${flow(d, side, river, mask)}</g>`;
  const gate = dam && dam.scene.y + dam.scene.h * 0.5;
  const home = spring && spring.scene.y + spring.scene.h * 0.62;
  if (spring) svg += pool(spring.scene.cx, home, river) + roe(spring.scene.cx, home, river, rnd);
  svg += `<path data-trail d="${d}" fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".55"/>`;
  if (dam) svg += weir(dam.scene.cx, gate, river);
  below.innerHTML = `${svg}${board}<g data-woods></g>`;

  const trail = below.querySelector('[data-trail]');
  const samples = sample(trail);
  below.querySelector('[data-woods]').innerHTML = woods(stretches, samples, { width, river, phone }, rnd);

  let roof = '';
  if (tunnel) {
    const [top, foot] = [tunnel.y + innerHeight * 0.32, tunnel.foot - 60];
    roof += mountain({ width, top, foot, into: xAt(samples, top), out: xAt(samples, foot), river }, rnd);
  }
  // The scenes before and after lap over the river's ends.
  if (over) roof += `<path d="${coast(width, 34, 30, rnd)}V-60H0Z" fill="${over}"/>`;
  if (under) roof += `<path d="${coast(width, height - 30, 40, rnd)}V${height + 60}H0Z" fill="${under}"/>`;
  above.innerHTML = roof;

  return { samples, trail, river, gate, home, end: home ?? height + 160, start: sea ? 40 : -160 };
}
