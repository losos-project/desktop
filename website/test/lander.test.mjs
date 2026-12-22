// The front page's colours: every shade comes from the brand's palette, so a
// new brand colour must still leave the words on each stretch of land legible.
import assert from 'node:assert/strict';
import test from 'node:test';

import palette from '../src/lander/palette.js';

const { brand, land, tone, isLight } = palette;

function luminance(colour) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const v = parseInt(colour.slice(i, i + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a, b) {
  const [dark, light] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (light + 0.05) / (dark + 0.05);
}

test('a tone runs from one colour to the other', () => {
  assert.equal(tone('#000000', '#ffffff', 0), '#000000');
  assert.equal(tone('#000000', '#ffffff', 0.5), '#808080');
  assert.equal(tone('#0a0e12', '#48b3c0', 1), '#48b3c0');
});

test('words are legible on every stretch of the river', () => {
  for (const [name, colour] of Object.entries(land)) {
    const words = isLight(colour) ? brand.ground : brand.ink;
    assert.ok(contrast(words, colour) >= 4.5, `${name}: ${contrast(words, colour).toFixed(1)}`);
  }
});

test('the wall gets whichever words read better on it', () => {
  const walls = [tone(brand.ink, brand.stripe, 0.6), tone(brand.ground, brand.accent, 0.52)];
  for (let t = 0; t <= 1; t += 0.05) {
    const wall = tone(...walls, t);
    const [dark, light] = [contrast(brand.ground, wall), contrast(brand.ink, wall)];
    assert.ok(isLight(wall) ? dark > light - 0.4 : light > dark - 0.4, `${wall}: ${dark.toFixed(1)}, ${light.toFixed(1)}`);
  }
});
