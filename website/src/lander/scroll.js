// What the front page's scenes share: where the page has been scrolled to,
// damped so a mouse wheel's steps read as one movement, and the salmon.
// Nothing here runs while the page is rendered to HTML; a scene calls these
// from an effect and hands over a signal that ends them.
import { useEffect, useRef } from 'react';

export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const mix = (a, b, t) => a + (b - a) * t;
export const ramp = (v, a, b) => clamp((v - a) / (b - a));
/** 0 before `a`, 1 after `b`, and eased between them. */
export const step = (v, a, b) => {
  const t = ramp(v, a, b);
  return t * t * (3 - 2 * t);
};

export const prefersStill = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** Runs `scene(element, signal)` on the element the returned ref is given. */
export function useScene(scene) {
  const ref = useRef(null);
  useEffect(() => {
    const end = new AbortController();
    scene(ref.current, end.signal);
    return () => end.abort();
  }, [scene]);
  return ref;
}

/** How far a track has passed behind the pin held inside it, from 0 to 1. */
export function held(track, pin) {
  const t = track.getBoundingClientRect();
  const p = pin.getBoundingClientRect();
  return clamp((p.top - t.top) / Math.max(1, t.height - p.height));
}

/** Shows or hides an element that fades, so a faded one takes no clicks. */
export function fade(el, opacity) {
  el.style.opacity = opacity;
  el.style.visibility = opacity > 0.001 ? 'visible' : 'hidden';
}

/** Calls `draw(value)` as `read()` changes with the scroll, easing towards it. */
export function follow(read, draw, signal, speed = 0.13) {
  const pace = prefersStill() ? 1 : speed;
  let now = read();
  let busy = false;
  const tick = () => {
    if (signal.aborted) return;
    const want = read();
    now += (want - now) * pace;
    if (Math.abs(want - now) < 0.0002) now = want;
    draw(now);
    busy = now !== want;
    if (busy) requestAnimationFrame(tick);
  };
  const wake = () => {
    if (busy) return;
    busy = true;
    requestAnimationFrame(tick);
  };
  addEventListener('scroll', wake, { passive: true, signal });
  addEventListener('resize', wake, { signal });
  draw(now);
  return wake;
}

/** Swims the salmon: slowly at rest, harder the faster the page moves. */
export function swim(bodies, signal, frames = 12) {
  const show = (phase) => {
    for (const el of bodies) {
      el.style.backgroundPosition = `0 ${((Math.floor(phase) % frames) * 100) / (frames - 1)}%`;
    }
  };
  show(0);
  if (prefersStill()) return;
  let [phase, last, push, then] = [0, scrollY, 0, 0];
  let seen = false;
  const beat = (t) => {
    if (signal.aborted || !seen) return;
    const dt = Math.min(50, t - then) / 1000;
    then = t;
    push = Math.max(push * 0.94, Math.min(26, Math.abs(scrollY - last) * 0.9));
    last = scrollY;
    phase += dt * (8 + push);
    show(phase);
    requestAnimationFrame(beat);
  };
  // Off screen it rests.
  const watch = new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting && !seen) requestAnimationFrame(beat);
    seen = entry.isIntersecting;
  });
  watch.observe(bodies[0]);
  signal.addEventListener('abort', () => watch.disconnect());
}
