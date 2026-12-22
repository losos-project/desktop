// The room: a window on the town, and the desk in front of it. Drawn once;
// `room.light(minute)` moves the sun, the stars and the lamp.
import { brand, tone } from '../palette';
import { clamp, prefersStill, ramp, step } from '../scroll';
import { light } from './hours';

const { ground, ink, muted, accent, stripe, sunk, line } = brand;
const pane = { x: 90, y: 40, w: 730, h: 400 };
const houses = [[118, 330, 54, 60], [180, 312, 46, 78], [232, 338, 60, 52], [640, 322, 50, 68], [700, 300, 44, 90], [752, 336, 56, 54]];
const list = (count, draw) => Array.from({ length: count }, (_, i) => draw(i)).join('');

const house = ([x, y, w, h], n) =>
  `<path d="M${x - 5} ${y}L${x + w / 2} ${y - 24}L${x + w + 5} ${y}Z" fill="${tone(accent, ground, 0.55)}"/><rect x="${x}" y="${y}" width="${w}" height="${h + 40}" fill="${tone(ink, stripe, 0.25)}"/>${list(4, (i) =>
    `<rect data-lit="${n * 4 + i}" x="${x + 9 + (i >> 1) * (w - 30)}" y="${y + 10 + (i % 2) * 24}" width="12" height="14"/>`)}`;

const outside = `<defs><linearGradient id="losos-sky" x2="0" y2="1"><stop data-high/><stop data-low offset="1"/></linearGradient>
  <clipPath id="losos-pane"><rect x="${pane.x}" y="${pane.y}" width="${pane.w}" height="${pane.h}"/></clipPath></defs>
  <g clip-path="url(#losos-pane)"><rect x="${pane.x}" y="${pane.y}" width="${pane.w}" height="${pane.h}" fill="url(#losos-sky)"/>
  <g data-stars fill="${ink}">${list(34, (i) => `<circle cx="${100 + ((i * 193) % 710)}" cy="${50 + ((i * 71) % 210)}" r="${1.3 + (i % 3) * 0.7}"/>`)}</g>
  <circle data-sun r="40" fill="#fff"/><g data-moon><circle r="30" fill="${ink}"/><circle cx="-9" cy="-6" r="6" fill="${muted}"/><circle cx="8" cy="9" r="4" fill="${muted}"/></g>
  <path data-hill d="M90 330Q210 230 340 310T600 280T820 320V440H90Z" opacity=".5"/><path data-hill d="M90 380Q250 320 420 372T820 350V440H90Z"/>
  <g data-town>${houses.map(house).join('')}</g><g data-lights></g></g>`;

const frame = `<path data-frame d="M90 40H820V440H90ZM455 40V440" fill="none" stroke-width="16"/><rect data-frame x="66" y="440" width="778" height="20"/>
  <rect data-desk x="-2600" y="690" width="3700" height="300"/><rect x="-2600" y="690" width="3700" height="12" fill="#fff" opacity=".12"/>
  <rect x="462" y="655" width="96" height="36" fill="${sunk}"/><path d="M390 690h240l-14-14H404Z" fill="${line}"/>`;

const onDesk = `<path data-glow d="M126 505L10 690H226L150 505Z" fill="${ink}"/><path d="M96 690h70v-12h-26V500h-8V678H96Z" fill="${line}"/><path d="M96 512h72l-16-58h-40Z" fill="${accent}"/><path d="M132 454h20l16 58h-36Z" fill="${tone(accent, ground, 0.25)}"/>
  <path d="M806 690l-8-62h64l-8 62Z" fill="${stripe}"/><path d="M830 690h24l8-62h-32Z" fill="${accent}"/><path d="M830 630C800 590 790 550 800 520C826 550 832 590 830 630C832 580 846 540 876 524C882 566 862 604 830 630Z" fill="${tone(accent, ground, 0.35)}"/><path d="M830 630C826 590 828 540 838 500C856 540 848 596 830 630Z" fill="${tone(accent, ground, 0.55)}"/>
  <g data-stick><rect x="188" y="668" width="58" height="22" rx="4" fill="${accent}"/><rect x="246" y="672" width="20" height="14" fill="${ink}"/><rect x="250" y="675" width="5" height="4" fill="${line}"/></g>
  <g data-cat><path d="M646 440c-4-40 20-64 52-64 8-16 6-22 8-34l14 12h16l14-12c4 22 2 34-6 46 10 18 10 36 8 52Z" fill="${sunk}"/><path data-tail d="M650 436c-34 4-40 40-20 62" fill="none" stroke="${sunk}" stroke-width="13" stroke-linecap="round"/><g fill="${stripe}"><circle cx="720" cy="366" r="3.4"/><circle cx="738" cy="366" r="3.4"/></g></g>`;

/** Where something that rises and sets stands, from `up` to `down`. */
const arc = (minute, up, down) => {
  const t = (minute - up) / (down - up);
  return [pane.x + pane.w * t, 350 - Math.sin(clamp(t, -0.1, 1.1) * Math.PI) * 250];
};

export function drawRoom(far, near) {
  far.innerHTML = outside + frame;
  near.innerHTML = onDesk;
  const one = (name) => far.querySelector(`[data-${name}]`) ?? near.querySelector(`[data-${name}]`);
  const all = (name) => [...far.querySelectorAll(`[data-${name}]`)];
  const part = Object.fromEntries(['high', 'low', 'stars', 'sun', 'moon', 'town', 'desk', 'glow', 'stick', 'cat', 'tail', 'lights'].map((n) => [n, one(n)]));
  const windows = all('lit');
  part.lights.append(...windows);
  const still = prefersStill();

  return (minute) => {
    const dark = ramp(minute, 1130, 1300);
    part.high.setAttribute('stop-color', light('high', minute));
    part.low.setAttribute('stop-color', light('low', minute));
    part.desk.setAttribute('fill', light('desk', minute));
    for (const hill of all('hill')) hill.setAttribute('fill', light('hills', minute));
    for (const el of all('frame')) el.setAttribute(el.tagName === 'path' ? 'stroke' : 'fill', tone('#ffffff', line, dark));
    const [sx, sy] = arc(minute, 390, 1150);
    part.sun.setAttribute('transform', `translate(${sx} ${sy})`);
    const [mx, my] = arc(minute, 1190, 1660);
    part.moon.setAttribute('transform', `translate(${mx} ${my})`);
    part.moon.style.opacity = ramp(minute, 1190, 1230);
    part.stars.style.opacity = dark;
    part.town.style.filter = `brightness(${1 - dark * 0.72})`;
    for (const el of windows) {
      const n = Number(el.dataset.lit);
      const on = minute > 1130 + ((n * 37) % 120) && minute < 1300 + ((n * 53) % 260);
      el.setAttribute('fill', on ? ink : tone(accent, ground, 0.6));
    }
    part.glow.style.opacity = 0.3 * step(minute, 1150, 1200) * (1 - step(minute, 1270, 1310));
    part.stick.style.opacity = 1 - step(minute, 700, 750);
    const cat = step(minute, 880, 980);
    part.cat.style.opacity = cat;
    part.cat.setAttribute('transform', `translate(${(1 - cat) * 120} -134)`);
    part.tail.setAttribute('transform', `rotate(${still ? 0 : Math.sin(minute / 9) * 7} 650 436)`);
  };
}
