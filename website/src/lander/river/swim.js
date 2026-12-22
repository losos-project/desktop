// Moves the salmon along the river with the scroll, and what it passes.
import { clamp, follow, mix, prefersStill, ramp, step, swim } from '../scroll';
import { drawMap } from './map';

function pass(map, below, y) {
  const near = (from, to) => step(y, from * innerHeight, to * innerHeight);
  if (map.gate) {
    // The middle boards lift as the salmon comes; the crate bumps the end one.
    const open = step(y, map.gate - innerHeight * 0.42, map.gate - innerHeight * 0.16);
    below.querySelectorAll('.board').forEach((el, i) => {
      if (i > 0 && i < 4) el.style.opacity = 1 - open;
    });
    const close = ramp(y, map.gate - innerHeight * 0.9, map.gate);
    const fall = mix(-innerHeight * 0.34, -52, Math.min(1, close * 1.25));
    const bump = Math.abs(Math.sin(close * 14)) * 12 * close;
    below.querySelector('.crate').setAttribute('transform', `translate(${map.river * 0.6} ${fall - bump}) rotate(${mix(-30, 6, close)})`);
  }
  if (map.home) {
    below.querySelectorAll('.egg').forEach((el, i) => {
      const late = map.home / innerHeight + i * 0.006;
      el.style.transform = `scale(${near(late - 0.45, late - 0.2)})`;
    });
  }
}

/** The river scene: its map, rebuilt when the page's width changes, and its fish. */
export function riverScene(edges) {
  return (main, signal) => {
    const [below, above] = main.querySelectorAll(':scope > svg');
    const fish = main.querySelector('[data-fish]');
    const still = prefersStill();
    let map;
    let roll = 1;

    const place = (y) => {
      const { samples } = map;
      const want = clamp(y, map.start, map.end);
      const next = samples.findIndex((s) => s[1] >= want);
      const i = next < 0 ? samples.length - 1 : Math.max(1, next);
      const [a, b] = [samples[i - 1], samples[i]];
      const t = ramp(want, a[1], b[1] || 1);
      const [tail, head] = [samples[Math.max(0, i - 9)], samples[Math.min(samples.length - 1, i + 9)]];
      const angle = Math.atan2(head[1] - tail[1], head[0] - tail[0]);
      if (Math.abs(Math.cos(angle)) > 0.1) roll = Math.sign(Math.cos(angle));
      const [x, w, h] = [mix(a[0], b[0], t), fish.offsetWidth, fish.offsetHeight];
      fish.style.transform = `translate(${x - w / 2}px,${want - h / 2}px) rotate(${angle}rad)`;
      fish.style.setProperty('--roll', roll);
      const [from, to] = [map.born, mix(a[2], b[2], t)];
      map.trail.style.strokeDasharray = `0 ${from} ${Math.max(0, to - from)} ${samples.at(-1)[2] * 2}`;
      pass(map, below, want);
    };
    const read = () => {
      const { top, height } = main.getBoundingClientRect();
      // At sea it starts below the page's first words and closes on the middle.
      const low = map.start > 0 && innerWidth <= 760 ? 0.76 : 0.62;
      const line = mix(low, 0.58, ramp(-top, 0, innerHeight / 2));
      if (!still) return innerHeight * line - top;
      // Without motion it waits where it is seen: at sea, or home.
      return map.home ?? Math.min(height, innerHeight * low);
    };
    const build = () => {
      map = drawMap(main, below, above, edges);
      const first = map.samples.find((s) => s[1] >= innerHeight * 0.62);
      map.born = map.start > 0 ? first[2] : 0;
      place(read());
    };

    build();
    const wake = follow(read, place, signal, 0.12);
    swim([...fish.children], signal);
    let timer;
    const again = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (signal.aborted) return;
        build();
        wake();
      }, 150);
    };
    const resized = new ResizeObserver(again);
    resized.observe(main);
    signal.addEventListener('abort', () => resized.disconnect());
  };
}
