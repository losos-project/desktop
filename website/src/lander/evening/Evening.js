// The evening online: what someone did, and what the network gets to keep.
import React from 'react';

import Secret from '../Secret';
import motion from '../motion.module.css';
import { hideAt, tellAt } from './scene';
import styles from './evening.module.css';

const parts = [
  { title: 'What your Wi\u2011Fi can write down', text: 'Every site and app looks up a name before it connects. On most computers, whoever runs the network can read those lookups.' },
  { title: 'First, the trackers go', text: 'LosOS Desktop answers for known ad and tracker names itself. The question never leaves the computer, whichever app asked it.' },
  { title: 'Then the names', text: 'Lookups travel encrypted to Quad9 or Mullvad. The network sees that you asked something, not what. It can still see which servers you connect to.' },
  { title: 'Then everything', text: 'Turn on schizo mode and all of it goes through Tor, from a machine of its own.' },
];

const log = [
  ['forecast.example', 'Weather'],
  ['pixel.adsrv.example', 'Weather', true],
  ['clinic-bratislava.example', 'Browser'],
  ['metrics.adsrv.example', 'Browser', true],
  ['jobs-vienna.example', 'Browser'],
  ['mybank.example', 'Browser'],
  ['track.shopstat.example', 'Music', true],
  ['late-night-radio.example', 'Music'],
  ['post.example', 'Mail'],
];

function Sentence() {
  return (
    <section className={`${styles.sentence} ${motion.track}`}>
      <div className={`${styles.pin} ${motion.pin}`}>
        <h2 className={motion.late}>
          Tonight you looked up <Secret when={tellAt(0)} after=",">a lump behind the ear</Secret> read about{' '}
          <Secret when={tellAt(5)} after=",">quitting without notice</Secret> checked{' '}
          <Secret when={tellAt(8)}>your balance</Secret> twice, and wrote to{' '}
          <Secret when={tellAt(10)} after=".">Anna</Secret>
        </h2>
        <p>That stays at home. Keep scrolling and watch what other people get to read.</p>
      </div>
    </section>
  );
}

function Log() {
  return (
    <section className={`${styles.log} ${motion.track}`}>
      <div className={`${styles.pin} ${motion.pin}`}>
        <div className={`${styles.parts} ${motion.late}`}>
          {parts.map((p, i) => (
            <div key={p.title} data-draw={`part-${i}`}>
              <h2>{p.title}</h2>
              <p>{p.text}</p>
            </div>
          ))}
        </div>
        <div className={`${styles.sheet} ${motion.late}`}>
          <h3>Router log, Tuesday evening</h3>
          <ol>
            {log.map(([name, app, tracker], i) => (
              <li key={name} data-tracker={tracker} style={{ '--row': i }}>
                <Secret when={hideAt.name(i)}>{name}</Secret>
                <Secret when={hideAt.app(i)}>{app}</Secret>
              </li>
            ))}
          </ol>
          <div className={styles.left} data-draw="end-of-log">One Tor relay, all evening. End of log.</div>
        </div>
      </div>
    </section>
  );
}

export default function Evening() {
  return (
    <>
      <Sentence />
      <Log />
    </>
  );
}
