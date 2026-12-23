// The front page's motion is written into its stylesheet when the site is
// built, so what the browser works out from it has to match the scenes.
import assert from 'node:assert/strict';
import test from 'node:test';

import * as bakery from '../src/lander/bake.js';

const { bake, follow } = bakery;
const clamp = (low, value, high) => Math.min(Math.max(value, low), high);

/** What a browser makes of a `calc()` that follows `--q`. */
const worked = (css, q) =>
  new Function('clamp', 'calc', `return ${css.replaceAll('var(--q)', q)}`)(clamp, (v) => v);

test('a line drawn from the scroll position keeps to the scene', () => {
  const scene = (t) => Math.sin(t * 9) * 130;
  const css = follow(Array.from({ length: 1001 }, (_, i) => scene(i / 1000)));
  for (let t = 0; t <= 1; t += 0.01) {
    assert.ok(Math.abs(worked(css, t) - scene(t)) < 2, `${t}: ${worked(css, t)}, not ${scene(t)}`);
  }
});

test('what stands still is written as it is', () => {
  assert.equal(bake(() => ({ sun: { opacity: 1 } })), '[data-draw="sun"]{opacity:1}');
});

test('colours and units keep their shape', () => {
  const css = bake((t) => ({ sun: { fill: t < 0.5 ? '#000000' : '#ffffff', transform: `translate(${t * 10}px,4%)` } }));
  assert.match(css, /fill:rgb\(calc\(0 .*\) calc\(0 .*\) calc\(0 .*\)\)/);
  assert.match(css, /translate\(calc\(\(0 .*\)\*1px\),4%\)/);
});

test('a style that changes shape on the way is refused', () => {
  const colours = Array.from({ length: 1001 }, (_, i) => (i ? 'rotate(1deg)' : 'none'));
  assert.throws(() => follow(colours), /changes shape/);
});
