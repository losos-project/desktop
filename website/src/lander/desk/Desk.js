// The desk: one held screen in which the desktop comes apart into the
// machines behind it, goes back together and is worked at until night.
import React from 'react';
import Link from '@docusaurus/Link';

import Secret from '../Secret';
import { apps, desktop, salmon, search } from '../pictures';
import motion from '../motion.module.css';
import { hours } from './hours';
import { far, near } from './room';
import { coverAt } from './scene';
import styles from './desk.module.css';
import monitor from './monitor.module.css';
import slab from './sheets.module.css';
import swim from '../swim.module.css';

// The sheets, from the hardware up. A label is one of the eight colours the
// desktop draws a machine's windows in.
const sheets = [
  { hardware: ['Wi-Fi card', 'USB ports', 'Graphics', 'Processor and memory', 'Disk'] },
  { host: { title: 'The host', text: 'Linux with KVM, systemd, libvirt and the derisk desktop. No Wi-Fi driver, no USB drive, no app from the internet.' } },
  {
    guards: [
      { title: 'Network', text: 'Holds the network cards', label: 'orange' },
      { title: 'USB', text: 'Holds the USB controllers', label: 'yellow' },
      { title: 'Files', text: 'Mounts drives, has no network', label: 'green' },
      { title: 'Tor', text: 'The way out in schizo mode', label: 'purple' },
    ],
  },
  {
    machines: [
      { title: 'Apps from Flathub', text: 'One machine for all of them', label: 'blue' },
      { title: 'The Agent', text: 'Works on a copy of your folder', label: 'gray' },
      { title: 'Untrusted', text: 'One you made and labelled red', label: 'red' },
      { title: 'Windows, Android', text: 'Their apps open beside yours', label: 'orange' },
    ],
  },
];

function Tile({ title, text, label }) {
  return (
    <div className={slab.tile} data-label={label}>
      <span>{title}</span>
      <small>{text}</small>
    </div>
  );
}

function Sheets() {
  const [{ hardware }, { host }, { guards }, { machines }] = sheets;
  return (
    <div className={slab.sheets} data-draw="sheets">
      <div className={slab.hardware} data-draw="sheet-0">{hardware.map((name) => <div key={name}>{name}</div>)}</div>
      <div className={slab.host} data-draw="sheet-1"><Tile {...host} /></div>
      <div className={slab.guards} data-draw="sheet-2">{guards.map((g) => <Tile key={g.title} {...g} />)}</div>
      <div className={slab.apps} data-draw="sheet-3">{machines.map((a) => <Tile key={a.title} {...a} />)}</div>
      <div className={slab.desktop} data-draw="sheet-4" style={desktop} />
    </div>
  );
}

// What is on the screen that gets shared: a line's words, and its secret.
const terminal = [
  ['$', 'cat notes.txt'],
  ['', 'Call the bank before Friday.'],
  ['', 'Card: ', '4000 0012 3456 7899'],
  ['', 'IBAN: ', 'SK89 7500 0000 1234 5671'],
  ['', 'Mail Anna: ', 'anna@post.example'],
  ['$', "grep -E 'TOKEN|PASS' .env"],
  ['', 'TOKEN=', 'ghp_x7Qm2VbT9sLk4RwZ1nYe'],
  ['', 'PASSWORD=', 'correct-horse-battery'],
  ['$', 'git log --oneline -1'],
];
const secrets = (lines) => lines.flatMap(([, , secret]) => (secret ? secret.split(' ') : [])).length;
const covered = coverAt(secrets(terminal));

function Terminal() {
  return (
    <div className={monitor.shot} data-draw="screen-shot">
      {terminal.map(([prompt, text, secret], n) => (
        <div key={text}>
          {prompt && <><em>{prompt}</em> </>}{text}
          {secret && <Secret when={(i) => covered(secrets(terminal.slice(0, n)) + i)}>{secret}</Secret>}
        </div>
      ))}
    </div>
  );
}

const Drawing = ({ svg }) => <svg viewBox="0 0 900 760" dangerouslySetInnerHTML={{ __html: svg }} />;

function Room() {
  return (
    <div className={monitor.room} data-draw="room">
      <Drawing svg={far} />
      <div className={monitor.monitor}>
        <div className={monitor.tiled} data-draw="screen-tiled" style={desktop} />
        <div className={monitor.palette} data-draw="screen-palette" style={search} />
        <div className={monitor.store} data-draw="screen-store" style={apps} />
        <Terminal />
        <div className={monitor.game} data-draw="screen-game"><u data-draw="game-sea" /><i className={swim.stroke} data-draw="game-fish" style={salmon} /><b>1 280 m</b></div>
      </div>
      <Drawing svg={near} />
    </div>
  );
}

export default function Desk() {
  return (
    <section className={`${styles.track} ${motion.track}`}>
      <div className={`${styles.pin} ${motion.pin}`}>
        <div className={motion.late}>
          <div className={styles.view} data-draw="view">
            <div className={styles.stage} data-draw="wall" aria-hidden="true">
              <Room />
              <Sheets />
            </div>
            <div className={styles.words} data-draw="words">
              {hours.filter((h) => h.title).map((h, i) => (
                <div key={h.title} className={styles.hour} style={{ '--i': i }}>
                  <h2>{h.title}</h2>
                  <p>{h.text}</p>
                  {h.to && <p><Link to={h.to}>{h.link}</Link></p>}
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
