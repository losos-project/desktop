// A stretch of river the page scrolls along: sections of text with the land
// drawn behind them. The salmon swims past each one's `work`.
import React from 'react';

import motion from '../motion.module.css';
import { salmon } from '../pictures';
import swim from '../swim.module.css';
import { Fork, Mountain, Spring, Weir } from './Landmarks';
import { coast } from './land';
import reach from './reach.module.css';
import styles from './river.module.css';
import swimmer from './swimmer.module.css';
import { scenery } from './woods';

const works = { fork: Fork, spring: Spring, tunnel: Mountain, weir: Weir };
const straight = 'M.5 0V1';
const bend = 'M0 0C0 .5 1 .5 1 1';

/** A coast at `from`, and the land of that colour below it. */
function Ground({ land, from = 0, height = 46, seed }) {
  return (
    <div className={styles.ground} style={{ '--land': `var(--${land})`, '--from': `${from}px` }}>
      <Coast d={`${coast(height, seed)}V70H0Z`} />
    </div>
  );
}

const Coast = ({ d, className = '', ...rest }) => (
  <svg className={`${styles.coast} ${className}`} viewBox="0 -70 2600 140" preserveAspectRatio="none" {...rest}>
    <path d={d} />
  </svg>
);

const layers = ['shade', 'bed', 'mid', 'top'];

/** One reach of the river (course.js) in each of its layers. */
function Reach({ kind, curve, sea, fading }) {
  const line = (paint) => (
    <path d={kind === 'into' || kind === 'back' ? bend : straight} style={paint ? { stroke: paint } : undefined} />
  );
  const box = { viewBox: '0 0 1 1', preserveAspectRatio: 'none' };
  return (
    <div className={`${reach.reach} ${reach[kind]}`} data-reach={kind} data-curve={curve} style={curve && { '--name': `--curve-${curve}` }}>
      {!sea && layers.map((layer) => (
        <svg key={layer} className={reach[layer]} {...box}>
          {line(fading && layers.indexOf(layer) > 1 && `url(#losos-${layer}-${kind})`)}
        </svg>
      ))}
      <div className={`${reach.wake} ${motion.passed}`}>
        <div className={motion.late}><svg {...box}>{line()}</svg></div>
      </div>
    </div>
  );
}

/** What the river's upper layers fade in with, off the coast. */
const tides = Object.entries({ into: [0.42, 0.98], beside: [-0.54, 0.78] }).flatMap(([kind, [from, to]]) =>
  [['mid', 'deep'], ['top', 'shallow']].map(([layer, colour]) => (
    <linearGradient key={kind + layer} id={`losos-${layer}-${kind}`} gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={from} y2={to}>
      <stop stopColor={`var(--${colour})`} stopOpacity="0" />
      <stop offset="1" stopColor={`var(--${colour})`} />
    </linearGradient>
  )));

function Woods({ land, work }) {
  const found = scenery(land, work);
  if (!found) return null;
  const sets = Object.entries(found.sets).map(([name, uses]) => `<g class="${styles[name]}">${uses}</g>`);
  return <svg className={styles.woods} aria-hidden="true" dangerouslySetInnerHTML={{ __html: `<defs>${found.shapes}</defs>${sets.join('')}` }} />;
}

/** `curve` numbers the first of the river's curves here: the salmon's way. */
export function Stretch({ land, work, curve, title, wide, right, children }) {
  const place = [styles.stretch, right && styles.right, styles[work]].filter(Boolean).join(' ');
  const [Title, Work] = [wide ? 'h1' : 'h2', works[work]];
  const [sea, first] = [work === 'sea', curve === 1];
  const shore = land === 'shore';
  return (
    <section className={place} data-work={work}>
      {shore && <><Ground land="stripe" from={-26} height={40} seed={3} /><Ground land="beach" height={40} seed={4} /></>}
      {!first && <Ground land={land} from={shore ? 60 : 0} height={shore ? 30 : 46} seed={work.length} />}
      {work === 'fork' && <Fork />}
      <Reach kind="into" curve={curve} sea={sea} fading={shore} />
      {!first && <><Reach kind="beside" fading={shore} /><Reach kind="back" curve={curve + 1} /></>}
      {!sea && <Reach kind="run" />}
      {Work && work !== 'fork' && <Work />}
      <Woods land={land} work={work} />
      <div className={styles.words}>
        <Title>{title}</Title>
        {children}
      </div>
    </section>
  );
}

/** `over` and `under` are the colours of the scenes that lap over its ends. */
export default function River({ name, land, over, under, children }) {
  return (
    <div className={styles.river} data-river={name} style={{ background: `var(--${land})` }}>
      <svg width="0" height="0" style={{ position: 'absolute' }} aria-hidden="true"><defs>{tides}</defs></svg>
      <div className={swimmer.drive} aria-hidden="true">
        <div className={swimmer.late}>
          <div className={swimmer.place} data-swims={land}>
            <div className={swimmer.fish}>
              <i className={`${swim.stroke} ${swimmer.shade}`} style={salmon} />
              <i className={swim.stroke} style={salmon} />
            </div>
          </div>
        </div>
      </div>
      {children}
      {over && <Coast className={`${styles.edge} ${styles.first}`} d={`${coast(30, 8)}V-70H0Z`} style={{ '--land': over }} />}
      {under && <Coast className={styles.edge} d={`${coast(40, 9)}V70H0Z`} style={{ '--land': under }} />}
    </div>
  );
}
