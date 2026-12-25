// derisk's own apps in the page: the GPUI views the desktop runs, built for
// WebAssembly (../../demo.js). The download is large, so it starts when asked
// for. The button is a link to the demo on its own page, which is what it
// does without JavaScript or in a new tab.
import React, { useState } from 'react';
import Layout from '@theme/Layout';
import useBaseUrl from '@docusaurus/useBaseUrl';

import still from '@site/../docs/images/tour-tiled.png';
import styles from './try.module.css';

function Still({ href, start }) {
  const open = (event) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey) return;
    event.preventDefault();
    start();
  };
  return (
    <div className={styles.still}>
      <img src={still} alt="" />
      <a className={styles.start} href={href} onClick={open}>
        Start derisk
      </a>
    </div>
  );
}

export default function Try() {
  const [running, setRunning] = useState(false);
  const demo = useBaseUrl('/derisk/demo.html');
  return (
    <Layout title="Try derisk" description="derisk's own apps, running in this page">
      <main className={styles.page}>
        <h1>Try derisk</h1>
        <p className={styles.about}>
          The desktop's own apps, built to run in a browser.
        </p>
        <div className={styles.screen}>
          {running ? (
            <iframe src={demo} title="derisk, running in this page" allow="clipboard-read; clipboard-write" />
          ) : (
            <Still href={demo} start={() => setRunning(true)} />
          )}
        </div>
        <p>
          The files, processes and settings in it are made up. They live in this page's memory, and
          reloading the page puts them back. The window manager is a stand-in: tiling, workspaces,
          the command palette and the Store need the real desktop.
        </p>
        <p>
          <a href={demo}>Open it on a page of its own</a>
        </p>
      </main>
    </Layout>
  );
}
