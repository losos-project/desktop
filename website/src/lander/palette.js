// The brand's own colours (losos-project/common, modules/branding/brand.nix),
// and the red of the salmon's side. Every other shade on the front page is
// two of these mixed, so changing one here recolours the whole page.
const brand = {
  ground: '#0a0e12',
  ink: '#e2e8ee',
  muted: '#94a2b0',
  accent: '#48b3c0',
  stripe: '#7bc8d1',
  sunk: '#10171d',
  line: '#212c36',
  rose: '#b5566a',
};

const parts = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const hex = (rgb) => `#${rgb.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}`;

/** The colour `t` of the way from one colour to another, both `#rrggbb`. */
function tone(from, to, t) {
  const [a, b] = [parts(from), parts(to)];
  return hex(a.map((v, i) => v + (b[i] - v) * t));
}

/** Whether dark words read better than light ones on this colour. */
function isLight(colour) {
  const [r, g, b] = parts(colour);
  return 0.299 * r + 0.587 * g + 0.114 * b > 106;
}

const { ground, ink, accent, stripe } = brand;
const water = {
  bed: tone(ground, accent, 0.34),
  mid: tone(ground, accent, 0.62),
  top: tone(ground, accent, 0.86),
};
// The land the river crosses, by the hour it is crossed at.
const land = {
  sea: tone(ground, accent, 0.16),
  beach: tone(ink, stripe, 0.2),
  shore: tone(ink, accent, 0.62),
  meadow: tone(ink, accent, 0.36),
  rock: brand.sunk,
  wood: tone(ground, accent, 0.13),
  dawn: tone(ink, stripe, 0.45),
};

module.exports = { brand, water, land, tone, isLight };
