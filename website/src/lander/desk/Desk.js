// The desk: one held screen in which the desktop comes apart into the
// machines behind it, goes back together and is worked at until night.
import React from 'react';
import Link from '@docusaurus/Link';

import Secret from '../Secret';
import { apps, desktop, salmon, search } from '../pictures';
import { useScene } from '../scroll';
import { deskScene } from './scene';
import { hours } from './hours';
import styles from './desk.module.css';
import monitor from './monitor.module.css';
import slab from './sheets.module.css';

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
    <div className={slab.sheets} data-scene>
      <div className={slab.hardware}>{hardware.map((name) => <div key={name}>{name}</div>)}</div>
      <div className={slab.host}><Tile {...host} /></div>
      <div className={slab.guards}>{guards.map((g) => <Tile key={g.title} {...g} />)}</div>
      <div className={slab.apps}>{machines.map((a) => <Tile key={a.title} {...a} />)}</div>
      <div className={slab.desktop} style={desktop} />
    </div>
  );
}

function Terminal() {
  return (
    <div className={monitor.shot} data-screen="shot">
      <div><em>$</em> cat notes.txt</div>
      <div>Call the bank before Friday.</div>
      <div>Card: <Secret>4000 0012 3456 7899</Secret></div>
      <div>IBAN: <Secret>SK89 7500 0000 1234 5671</Secret></div>
      <div>Mail Anna: <Secret>anna@post.example</Secret></div>
      <div><em>$</em> grep -E &apos;TOKEN|PASS&apos; .env</div>
      <div>TOKEN=<Secret>ghp_x7Qm2VbT9sLk4RwZ1nYe</Secret></div>
      <div>PASSWORD=<Secret>correct-horse-battery</Secret></div>
      <div><em>$</em> git log --oneline -1</div>
    </div>
  );
}

function Room() {
  return (
    <div className={monitor.room} data-room>
      <svg viewBox="0 0 900 760" />
      <div className={monitor.monitor}>
        <div className={monitor.tiled} data-screen="tiled" style={desktop} />
        <div className={monitor.palette} data-screen="palette" style={search} />
        <div className={monitor.store} data-screen="store" style={apps} />
        <Terminal />
        <div className={monitor.game} data-screen="game"><u data-sea /><i data-fish style={salmon} /><b>1 280 m</b></div>
      </div>
      <svg viewBox="0 0 900 760" />
    </div>
  );
}

export default function Desk() {
  return (
    <section className={styles.track} ref={useScene(deskScene)}>
      <div className={styles.pin} data-pin>
        <div className={styles.stage} aria-hidden="true">
          <Room />
          <Sheets />
        </div>
        <div className={styles.words} data-words>
          <p className={styles.clock} data-clock aria-hidden="true">09:05</p>
          {hours.filter((h) => h.title).map((h) => (
            <div key={h.title} className={styles.hour} data-hour>
              <h2>{h.title}</h2>
              <p>{h.text}</p>
              {h.to && <p><Link to={h.to}>{h.link}</Link></p>}
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
