// The arithmetic the front page's scenes are drawn with.
export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const mix = (a, b, t) => a + (b - a) * t;
export const ramp = (v, a, b) => clamp((v - a) / (b - a));
/** 0 before `a`, 1 after `b`, and eased between them. */
export const step = (v, a, b) => {
  const t = ramp(v, a, b);
  return t * t * (3 - 2 * t);
};
