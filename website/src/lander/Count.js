// How many people use LosOS Desktop, from the service their computers ping
// (docs/choice-screens.md). Asked again every ten seconds, and only while the
// numbers are on screen: the service is free as long as it may sleep.
import React, { useEffect, useRef, useState } from 'react';
import Link from '@docusaurus/Link';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';

import styles from './count.module.css';

const EVERY = 10_000;
// A service that slept answers its first question after about a minute.
const PATIENCE = 90_000;

async function ask(url, signal) {
  const answer = await fetch(url, { cache: 'no-store', signal });
  if (!answer.ok) throw new Error(`${answer.status}`);
  const { month, day } = await answer.json();
  return { month, day };
}

/** The counts, or null before the first answer, and whether the last question failed. */
function useCounts(url, box) {
  const [state, setState] = useState({ counts: null, silent: false });
  useEffect(() => {
    const end = new AbortController();
    let [seen, asking] = [false, false];
    const refresh = async () => {
      if (!seen || asking || document.hidden) return;
      asking = true;
      try {
        const counts = await ask(url, AbortSignal.any([end.signal, AbortSignal.timeout(PATIENCE)]));
        setState({ counts, silent: false });
      } catch {
        if (!end.signal.aborted) setState(({ counts }) => ({ counts, silent: true }));
      }
      asking = false;
    };
    const watch = new IntersectionObserver(([entry]) => {
      seen = entry.isIntersecting;
      refresh();
    });
    watch.observe(box.current);
    document.addEventListener('visibilitychange', refresh, { signal: end.signal });
    const timer = setInterval(refresh, EVERY);
    return () => {
      end.abort();
      watch.disconnect();
      clearInterval(timer);
    };
  }, [url, box]);
  return state;
}

function Figure({ value, when }) {
  return (
    <div>
      <dt>{value === 1 ? 'person' : 'people'} {when}</dt>
      <dd>{value === undefined ? '–' : value.toLocaleString('en')}</dd>
    </div>
  );
}

function Counted({ url }) {
  const box = useRef(null);
  const { counts, silent } = useCounts(url, box);
  let note = null;
  if (silent) note = 'The counter isn’t answering. This page keeps asking.';
  else if (!counts) note = 'The counter sleeps when nobody asks. It can take a minute to wake up.';
  return (
    <section className={styles.count} ref={box}>
      <h2>Using LosOS Desktop</h2>
      <dl>
        <Figure value={counts?.day} when="today" />
        <Figure value={counts?.month} when="this month" />
      </dl>
      <p><Link to="/choice-screens">How people are counted, and how to opt out</Link></p>
      {note && <p>{note}</p>}
    </section>
  );
}

/** Nothing where no service is named, as in the offline copy. */
export default function Count() {
  const { ping } = useDocusaurusContext().siteConfig.customFields;
  return ping ? <Counted url={ping} /> : null;
}
