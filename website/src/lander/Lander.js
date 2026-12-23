// The front page's story: one day with LosOS Desktop. A salmon, which is
// what "losos" means, swims upriver at dawn, the desktop is taken apart and
// worked at by day, the network's log is blacked out in the evening, and the
// river runs on underground and home by the next morning.
import React from 'react';
import Link from '@docusaurus/Link';

import Desk from './desk/Desk';
import { light } from './desk/hours';
import { deskMoves } from './desk/scene';
import Evening from './evening/Evening';
import { logMoves } from './evening/scene';
import Guide from './Guide';
import Plain from './Plain';
import { useDrive } from './drive';
import { brand, land, water, tone } from './palette';
import River, { Stretch } from './river/River';
import { weirMoves } from './river/Landmarks';
import { courseRules } from './river/course';
import styles from './lander.module.css';

const colours = {
  ...brand,
  ...land,
  bed: water.bed,
  deep: water.mid,
  shallow: water.top,
  soft: tone(brand.ink, brand.muted, 0.5),
};
const properties = Object.fromEntries(Object.entries(colours).map(([name, value]) => [`--${name}`, value]));

// How everything moves, which bake.js works out from the scenes.
const moves = [
  courseRules({ morning: ['sea', 'shore', 'weir'], night: ['tunnel', 'fork', 'spring'] }),
  weirMoves,
  deskMoves,
  logMoves,
].join('\n');

function Morning() {
  return (
    <River name="morning" land="sea" under={light('wall', 545)}>
      <Stretch land="sea" work="sea" curve={1} wide title="LosOS Desktop">
        <p>
          Losos is Slovak for salmon. This is a desktop operating system that treats everything
          outside your home as hostile water, and swims upstream anyway.
        </p>
        <div className={styles.actions}>
          <Link to="/installer">Install it</Link>
          <Link to="/overview">Read the docs</Link>
        </div>
      </Stretch>
      <Stretch land="shore" work="shore" curve={2} title="It arrives in one piece">
        <p>
          You install an image, not a pile of packages. The whole system sits on a read-only
          partition, and your settings and files live somewhere else.
        </p>
      </Stretch>
      <Stretch land="meadow" work="weir" curve={4} right title="Nothing altered gets past the weir">
        <p>
          Every block of the system is checked against a hash tree as it is read. The root of that
          tree is fixed at boot, so a changed block fails instead of running.
        </p>
        <p><Link to="/layout">Where the OS lives</Link></p>
      </Stretch>
    </River>
  );
}

function Night() {
  return (
    <River name="night" land="rock" over={brand.accent}>
      <Stretch land="rock" work="tunnel" curve={1} right title="Schizo mode goes underground">
        <p>
          The gateway to Tor is a machine of its own. If it stops, nothing goes out at all.
        </p>
        <p>
          Lost sight of the fish? So has your network. The sites you sign in to still know who
          you are.
        </p>
        <p><Link to="/schizo-mode">What schizo mode covers</Link></p>
      </Stretch>
      <Stretch land="wood" work="fork" curve={2} title="An update takes the other channel">
        <p>
          While you sleep, the next version is written beside the one you use. Restart when it
          suits you. It gets three tries to start, and if it can’t, the one before it
          carries on.
        </p>
      </Stretch>
      <Stretch land="dawn" work="spring" curve={4} right title="Home is encrypted">
        <p>
          Each person’s home is its own encrypted volume. A password or a security key opens
          it, and nobody else’s does.
        </p>
        <div className={`${styles.actions} ${styles.dark}`}>
          <Link to="/installer">Install LosOS Desktop</Link>
          <Link to="/overview">Read the docs</Link>
        </div>
        <p>
          It is early. <Link to="/not-done">What is not done</Link> is written down, at length.
        </p>
      </Stretch>
    </River>
  );
}

export default function Lander() {
  useDrive();
  return (
    <main className={styles.lander} style={properties}>
      <style dangerouslySetInnerHTML={{ __html: moves }} />
      <Plain />
      <Morning />
      <Desk />
      <Evening />
      <Night />
      <Guide />
    </main>
  );
}
