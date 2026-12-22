// The evening online: what someone did, and what the network gets to keep.
import React from 'react';

import Secret from '../Secret';
import { useScene } from '../scroll';
import { logScene, sentenceScene } from './scene';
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
    <section className={styles.sentence} ref={useScene(sentenceScene)}>
      <div className={styles.pin}>
        <h2>
          Tonight you looked up <Secret after=",">a lump behind the ear</Secret> read about{' '}
          <Secret after=",">quitting without notice</Secret> checked <Secret>your balance</Secret> twice,
          and wrote to <Secret after=".">Anna</Secret>
        </h2>
        <p>That stays at home. Keep scrolling and watch what other people get to read.</p>
      </div>
    </section>
  );
}

function Log() {
  return (
    <section className={styles.log} ref={useScene(logScene)}>
      <div className={styles.pin}>
        <div className={styles.parts}>
          {parts.map((p) => (
            <div key={p.title} data-part>
              <h2>{p.title}</h2>
              <p>{p.text}</p>
            </div>
          ))}
        </div>
        <div className={styles.sheet}>
          <h3>Router log, Tuesday evening</h3>
          <ol>
            {log.map(([name, app, tracker]) => (
              <li key={name} data-tracker={tracker}>
                <Secret>{name}</Secret>
                <Secret>{app}</Secret>
              </li>
            ))}
          </ol>
          <div className={styles.left} data-left>One Tor relay, all evening. End of log.</div>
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
