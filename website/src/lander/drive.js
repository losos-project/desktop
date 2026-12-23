// Scroll timelines for browsers from before them, such as Firefox up to 158:
// sets by script what motion.module.css and swimmer.module.css otherwise have
// the browser set. Everywhere else the page moves without this.
import { useEffect } from 'react';

import { clamp } from './ease';
import motion from './motion.module.css';
import swimmer from './river/swimmer.module.css';

/** How much of a box, and `more` pixels at each end, is above the salmon's line. */
function past(el, more = 0) {
  const { top, height } = el.getBoundingClientRect();
  return clamp((innerHeight * 0.58 - top + more) / Math.max(1, height + 2 * more));
}

function held(pin) {
  const [track, own] = [pin.parentElement.getBoundingClientRect(), pin.getBoundingClientRect()];
  return clamp((own.top - track.top) / Math.max(1, track.height - own.height));
}

function swum(drive) {
  const river = drive.parentElement;
  const bar = document.querySelector('.navbar').offsetHeight;
  const curves = [...river.querySelectorAll('[data-curve]')].map((el) => [`--f-${el.dataset.curve}`, past(el)]);
  return [
    ['--p', past(river, 160)],
    ['--down', clamp(((bar - river.getBoundingClientRect().top) / innerHeight + 0.58) / 2.58)],
    ...curves,
  ];
}

export function useDrive() {
  useEffect(() => {
    if (CSS.supports('animation-timeline: view()')) return undefined;
    const all = (name) => [...document.querySelectorAll(`.${name}`)];
    const reads = [
      ...all(motion.pin).map((el) => [el, () => [['--p', held(el)]]]),
      ...all(motion.passed).map((el) => [el, () => [['--p', past(el.parentElement)]]]),
      ...all(swimmer.drive).map((el) => [el, () => swum(el)]),
    ];
    let asked = 0;
    const draw = () => {
      asked = 0;
      // Reads the whole page before it writes to any of it.
      const found = reads.map(([el, read]) => [el, read()]);
      found.forEach(([el, values]) => values.forEach(([name, value]) => el.style.setProperty(name, value)));
    };
    const ask = () => { asked ||= requestAnimationFrame(draw); };
    const end = new AbortController();
    addEventListener('scroll', ask, { passive: true, signal: end.signal });
    addEventListener('resize', ask, { signal: end.signal });
    draw();
    return () => {
      end.abort();
      cancelAnimationFrame(asked);
    };
  }, []);
}
