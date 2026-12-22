// The evening's two scrolls: a sentence about it that gets blacked out, and
// the router's log of it, which loses its trackers, its names and its rest.
import { fade, follow, held, prefersStill, step } from '../scroll';

const cover = (el, mark, bar) => {
  el.style.setProperty('--mark', mark);
  el.style.setProperty('--cover', bar);
};

export function sentenceScene(track, signal) {
  const pin = track.firstElementChild;
  const words = [...track.querySelectorAll('[data-secret]')];
  const still = prefersStill();
  follow(() => held(track, pin), (p) => {
    const q = still ? Number(p > 0.4) : p;
    words.forEach((word, i) => {
      const from = 0.06 + i * 0.035;
      cover(word, step(q, from, from + 0.07), step(q, from + 0.28, from + 0.34));
    });
  }, signal);
}

// Where each of the log's four parts begins.
const turns = [0, 0.24, 0.48, 0.72, 1.2];

export function logScene(track, signal) {
  const pin = track.firstElementChild;
  const parts = [...track.querySelectorAll('[data-part]')];
  const rows = [...track.querySelectorAll('li')].map((el) => ({
    el,
    tracker: 'tracker' in el.dataset,
    cells: [...el.querySelectorAll('[data-secret]')],
  }));
  const left = track.querySelector('[data-left]');
  const still = prefersStill();

  follow(() => held(track, pin), (progress) => {
    const p = still ? turns.filter((t) => progress >= t).at(-1) + 0.2 : progress;
    parts.forEach((el, i) => {
      const come = i ? step(p, turns[i], turns[i] + 0.04) : 1;
      fade(el, come * (1 - step(p, turns[i + 1] - 0.04, turns[i + 1])));
      el.style.transform = `translateY(${(1 - come) * 36}px)`;
    });
    rows.forEach(({ el, tracker, cells: [time, name, app] }, i) => {
      const at = (from, to) => step(p, from + i * 0.009, to + i * 0.009);
      const struck = tracker ? at(0.26, 0.32) : 0;
      el.style.setProperty('--struck', struck);
      el.style.opacity = 1 - struck * 0.55;
      cover(name, at(0.485, 0.52), at(0.51, 0.55));
      cover(time, 0, at(0.75, 0.79));
      cover(app, 0, at(0.75, 0.79));
    });
    const end = step(p, 0.88, 0.93);
    fade(left, end);
    left.style.transform = `translateY(${(1 - end) * 30}px)`;
  }, signal);
}
