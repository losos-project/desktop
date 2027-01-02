// The foot of the front page: how to get LosOS Desktop running, and every
// page of the documentation, grouped as sidebars.js groups them
// (landing-data.js).
import React from 'react';
import Link from '@docusaurus/Link';
import { usePluginData } from '@docusaurus/useGlobalData';

import styles from './guide.module.css';

const ways = [
  { title: 'From a USB stick', text: 'Start the installer ISO and put the newest release on a disk. It runs on x86-64 PCs, with UEFI or an old BIOS.', to: '/installer' },
  { title: 'Beside Windows', text: 'One program makes room on C: and adds LosOS. No stick needed.', to: '/windows-installer' },
  { title: 'From source', text: 'nix build makes the image, the ISO and a release.', to: '/building' },
];

export default function Guide() {
  const { groups } = usePluginData('landing-data');
  return (
    <div className={styles.guide}>
      <h2>Get it running</h2>
      <ul className={styles.ways}>
        {ways.map((w) => (
          <li key={w.to}>
            <Link to={w.to}>{w.title}</Link>
            <p>{w.text}</p>
          </li>
        ))}
      </ul>
      <h2>Every page of the documentation</h2>
      <div className={styles.index}>
        {groups.map((g) => (
          <nav key={g.label} aria-label={g.label}>
            <h3>{g.label}</h3>
            <ul>
              {g.pages.map((p) => <li key={p.id}><Link to={p.to}>{p.title}</Link></li>)}
            </ul>
          </nav>
        ))}
      </div>
      <p className={styles.credit}>
        The desktop shown is the nightly build of 1 January 2027, with made-up files and secrets.
        The evening, its log and the game are made up too. Salmon photo: NOAA Fisheries, which does not endorse LosOS.
      </p>
    </div>
  );
}
