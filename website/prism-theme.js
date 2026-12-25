// Code in derisk's accents. The colours are the custom properties of
// src/css/tokens.css, so this one theme serves both colour modes.
const accent = (name) => ({ color: `rgb(var(--${name}))` });

module.exports = {
  plain: { color: 'var(--foreground)', backgroundColor: 'var(--card)' },
  styles: [
    { types: ['keyword', 'boolean', 'important', 'atrule'], style: accent('violet') },
    { types: ['string', 'char', 'url', 'inserted'], style: accent('lime') },
    { types: ['number', 'constant', 'symbol', 'variable'], style: accent('amber') },
    { types: ['function', 'builtin', 'class-name', 'key', 'attr-name', 'property'], style: accent('teal') },
    { types: ['tag', 'selector', 'deleted'], style: accent('rose') },
  ],
};
