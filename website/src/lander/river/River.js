// A stretch of river the page scrolls along: sections of text with the land
// drawn behind them. The salmon swims past each one's `work`.
import React from 'react';

import { salmon } from '../pictures';
import { useScene } from '../scroll';
import styles from './river.module.css';

export function Stretch({ land, work, time, title, wide, right, children }) {
  const place = [styles.stretch, right && styles.right, styles[work]].filter(Boolean).join(' ');
  const Title = wide ? 'h1' : 'h2';
  return (
    <section className={place} data-land={land} data-work={work}>
      <div className={styles.words} data-words>
        {time && <time className={styles.time}>{time}</time>}
        <Title>{title}</Title>
        {children}
      </div>
      <div className={styles.scene} data-scene />
    </section>
  );
}

export default function River({ scene, children }) {
  return (
    <div className={styles.river} ref={useScene(scene)}>
      <svg className={styles.below} aria-hidden="true" />
      <div className={styles.fish} data-fish aria-hidden="true">
        <i className={styles.shade} style={salmon} />
        <i style={salmon} />
      </div>
      <svg className={styles.above} aria-hidden="true" />
      {children}
    </div>
  );
}
