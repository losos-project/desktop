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
  ['21:02', 'forecast.example', 'Weather'],
  ['21:02', 'pixel.adsrv.example', 'Weather', true],
  ['21:09', 'clinic-bratislava.example', 'Browser'],
  ['21:09', 'metrics.adsrv.example', 'Browser', true],
  ['21:31', 'jobs-vienna.example', 'Browser'],
  ['21:44', 'mybank.example', 'Browser'],
  ['21:44', 'track.shopstat.example', 'Music', true],
  ['22:15', 'late-night-radio.example', 'Music'],
  ['23:40', 'post.example', 'Mail'],
];

function Sentence() {
  return (
    <section className={styles.sentence} ref={useScene(sentenceScene)}>
      <div className={styles.pin}>
        <h2>
          Tonight you looked up <Secret after=",">a lump behind the ear</Secret> read about{' '}
          <Secret after=",">quitting without notice</Secret> checked <Secret>your balance</Secret> twice,
          and wrote to <Secret>Anna</Secret> at <Secret after=".">23:40</Secret>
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
            {log.map(([time, name, app, tracker]) => (
              <li key={name} data-tracker={tracker}>
                <Secret>{time}</Secret>
                <Secret>{name}</Secret>
                <Secret>{app}</Secret>
              </li>
            ))}
          </ol>
          <div className={styles.left} data-left>21:02 to 23:47, one Tor relay. End of log.</div>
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
