// What stands in the river: the weir, the fork an update takes, the spring it
// ends in and the mountain it runs under. All are placed on the river's middle
// (`--x`) and sized by its width (`--river`), in landmarks.module.css.
import React from 'react';

import { bake } from '../bake';
import { mix, step } from '../ease';
import motion from '../motion.module.css';
import { brand, tone } from '../palette';
import { random, ridge } from './land';
import peak from './mountain.module.css';
import reach from './reach.module.css';
import styles from './landmarks.module.css';

const { ground, ink, line, rose } = brand;
const each = (count, draw) => Array.from({ length: count }, (_, i) => draw(i));

/** What moves as the salmon comes the last `from` of the window's height. */
function Coming({ from, children }) {
  return (
    <div className={`${styles.coming} ${motion.line}`} style={{ height: `${from}vh` }}>
      <div className={motion.passed}><div className={motion.late}>{children}</div></div>
    </div>
  );
}

// The middle boards lift as the salmon comes; the crate bumps the end one.
const weirAt = (p) => {
  const fall = Math.min(1, p * 1.25);
  const bump = Math.abs(Math.sin(p * 14)) * 12 * p;
  return {
    board: { opacity: 1 - step(p, 0.533, 0.822) },
    crate: { transform: `translate(calc(var(--river) * 0.6),calc(${-34 * (1 - fall)}vh + ${-52 * fall - bump}px)) rotate(${mix(-30, 6, p)}deg)` },
  };
};
export const weirMoves = bake(weirAt);

export function Weir() {
  return (
    <div className={styles.weir}>
      <div className={styles.sill} />
      <Coming from={90}>
        <div className={styles.boards}>
          {each(5, (i) => <i key={i} data-draw={i > 0 && i < 4 ? 'board' : undefined} />)}
        </div>
        <div className={styles.posts}>{each(6, (i) => <i key={i} />)}</div>
        <svg className={styles.crate} data-draw="crate" viewBox="-24 -24 48 48">
          <rect x="-24" y="-24" width="48" height="48" rx="4" fill={tone(rose, ground, 0.25)} />
          <path d="M-24-24H24V-8H-24Z" fill={rose} />
          <path d="M-14 14L14-4M-14-4L14 14" stroke={ink} strokeWidth="5" strokeLinecap="round" />
        </svg>
      </Coming>
    </div>
  );
}

/** The second channel, drawn in the river's own layers. */
export function Fork() {
  return (
    <>
      <div className={styles.fork} data-side>
        {['shade', 'bed', 'mid', 'top'].map((layer) => (
          <svg key={layer} className={reach[layer]} viewBox="0 0 1 1" preserveAspectRatio="none">
            <path className={styles.far} d="M0 0C0 .2 1 .1 1 .5S0 .8 0 1" />
            <path className={styles.near} d="M0 0C0 .35 1 .175 1 .5S0 .65 0 1" />
          </svg>
        ))}
      </div>
      <div className={`${styles.sign} ${styles.next}`}>Next<span> version</span></div>
      <div className={`${styles.sign} ${styles.now}`}><b>Running now</b><em>Now</em></div>
    </>
  );
}

const rnd = random(11);
const roe = each(46, () => {
  const [a, r] = [rnd() * Math.PI * 2, Math.sqrt(rnd()) * 0.62];
  return [(Math.cos(a) * r).toFixed(3), (0.2 + Math.sin(a) * r * 0.75).toFixed(3)];
});

/** The round pool the river ends in, with roe in its gravel. */
export function Spring() {
  return (
    <div className={styles.spring}>
      <div className={styles.pool} />
      <Coming from={45}>
        {roe.map(([x, y], i) => <i key={`${x} ${y}`} className={styles.egg} style={{ '--ex': x, '--ey': y, '--i': i }} />)}
      </Coming>
    </div>
  );
}

const slopes = [
  { height: 70, every: 150, clear: 200, colour: tone(line, brand.accent, 0.1) },
  { height: 120, every: 230, colour: line },
  { height: 130, every: 260, colour: tone(line, ground, 0.4) },
];

/** The mountain, with an arch where the river goes in and one where it comes out. */
export function Mountain() {
  return (
    <div className={peak.mountain}>
      {slopes.map(({ height, every, clear, colour }, i) => (
        <div key={every} className={peak.slope} style={{ background: colour }}>
          <svg viewBox="-3000 -200 6000 201">
            <path d={`${ridge(height, every, 31 + i, clear)}V1H-3000V0Z`} fill={colour} />
          </svg>
        </div>
      ))}
      <div className={peak.into} />
      <div className={peak.out} />
    </div>
  );
}
