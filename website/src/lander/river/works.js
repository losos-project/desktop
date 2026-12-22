// What stands in the river: the weir, the fork an update takes, the spring
// it ends in and the mountain it runs under. Each returns SVG text.
import { brand, water, tone } from '../palette';

const { ground, ink, accent, stripe, line, rose } = brand;
const n = 5;

/** The weir, its boards, and the crate that does not get through. */
export function weir(x, y, river) {
  const span = river * 1.5;
  const board = span / n;
  const left = (i) => -span / 2 + i * board;
  const each = (count, draw) => Array.from({ length: count }, (_, i) => draw(i)).join('');
  return `<g transform="translate(${x} ${y})">
    <rect x="${-span / 2 - 34}" y="-26" width="${span + 68}" height="60" rx="4" fill="${ground}" opacity=".2"/>
    ${each(n, (i) => `<g class="board" data-i="${i}"><rect x="${left(i) + 3}" y="-20" width="${board - 6}" height="34" fill="${ink}"/><rect x="${left(i) + 3}" y="6" width="${board - 6}" height="8" fill="${brand.muted}"/></g>`)}
    ${each(n + 1, (i) => `<rect x="${left(i) - 7}" y="-36" width="14" height="66" rx="3" fill="${line}"/>`)}
    <g class="crate"><rect x="-24" y="-24" width="48" height="48" rx="4" fill="${tone(rose, ground, 0.25)}"/><path d="M-24-24H24V-8H-24Z" fill="${rose}"/><path d="M-14 14L14-4M-14-4L14 14" stroke="${ink}" stroke-width="5" stroke-linecap="round"/></g>
  </g>`;
}

const sign = (x, y, text, fill) => {
  const half = text.length * 4.6 + 16;
  return `<g transform="translate(${x} ${y})"><rect x="-4" width="8" height="54" fill="${line}"/><path d="M${-half}-20h${half * 2}v36h${-half * 2}z" fill="${fill}"/><text y="4" text-anchor="middle" fill="${ground}">${text}</text></g>`;
};

/** The second channel, leaving the river at `top` and joining it at `foot`. */
export function channel(x, top, foot, spread) {
  const mid = (top + foot) / 2;
  const side = x + spread;
  return `M${x} ${top}C${x} ${top + 120} ${side} ${top + 60} ${side} ${mid}S${x} ${foot - 120} ${x} ${foot}`;
}

export function signs(x, mid, spread, river, phone) {
  const away = Math.sign(spread) * river * (phone ? 0.82 : 0.95);
  return (
    sign(x + spread * 0.5, mid - 70, phone ? 'Next' : 'Next version', stripe) +
    sign(x - away, mid + 40, phone ? 'Now' : 'Running now', ink)
  );
}

/** The river's bed and lighter middle, along one path or two. */
export function flow(main, side, river, mask) {
  const path = (d, width, colour, opacity = 1) =>
    d ? `<path d="${d}" fill="none" stroke="${colour}" stroke-width="${width}" opacity="${opacity}"/>` : '';
  return `${path(side, river * 0.82, ground, 0.16)}${path(main, river + 34, ground, 0.16)}
    ${path(side, river * 0.7, water.bed)}${path(main, river, water.bed)}
    <g ${mask}>${path(side, river * 0.56, water.mid)}${path(main, river * 0.8, water.mid)}
    ${path(side, river * 0.26, water.top)}${path(main, river * 0.42, water.top)}</g>`;
}

/** A round pool the river ends in. */
export const pool = (x, y, river) =>
  [[0.95, water.bed], [0.84, water.mid], [0.55, water.top]]
    .map(([r, colour]) => `<circle cx="${x}" cy="${y}" r="${river * r}" fill="${colour}"/>`)
    .join('');

/** Roe in the gravel of the spring. */
export function roe(x, y, river, rnd) {
  let eggs = '';
  for (let i = 0; i < 46; i += 1) {
    const [a, r] = [rnd() * Math.PI * 2, Math.sqrt(rnd()) * river * 0.62];
    const [ex, ey] = [x + Math.cos(a) * r, y + river * 0.2 + Math.sin(a) * r * 0.75];
    eggs += `<g class="egg" data-i="${i}" style="transform-origin:${ex}px ${ey}px"><circle cx="${ex}" cy="${ey}" r="11" fill="${rose}"/><circle cx="${ex + 3}" cy="${ey + 2}" r="4.5" fill="${tone(rose, ground, 0.35)}"/><circle cx="${ex - 4}" cy="${ey - 4}" r="3" fill="${ink}"/></g>`;
  }
  return eggs;
}

/** The mountain between `top` and `foot`, with an arch where the river goes in and out. */
export function mountain({ width, top, foot, into, out, river }, rnd) {
  const ridge = (y, height, every, clear) => {
    const count = Math.ceil(width / every);
    let d = `M0 ${y}`;
    for (let i = 1; i <= count; i += 1) {
      const x = ((i - 0.5) * width) / count;
      const flat = clear && Math.abs(x - into) < river * 0.8 + every / 2;
      d += `L${x} ${flat ? y : y - height * (0.5 + rnd())}L${(i * width) / count} ${flat ? y : y - height * rnd() * 0.3}`;
    }
    return `${d}V${foot}H0Z`;
  };
  const arch = (x, y, up) => {
    const r = river * 0.62;
    const d = `M${-r} 0V${-40 * up}a${r} ${river * 0.5} 0 0 ${up > 0 ? 1 : 0} ${2 * r} 0V0`;
    return `<g transform="translate(${x} ${y})"><path d="${d}Z" fill="${ground}"/><path d="${d}" fill="none" stroke="${brand.muted}" stroke-width="12"/></g>`;
  };
  return `<path d="${ridge(top, 70, 150, true)}" fill="${tone(line, accent, 0.1)}"/>
    <path d="${ridge(top + 260, 120, 230)}" fill="${line}"/>
    <path d="${ridge(top + (foot - top) * 0.62, 130, 260)}" fill="${tone(line, ground, 0.4)}"/>
    ${arch(into, top, -1)}${arch(out, foot, 1)}`;
}
