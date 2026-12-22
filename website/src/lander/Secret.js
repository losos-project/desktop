// Text that a scene marks and then blacks out. Every word is a bar of its
// own, so a phrase can wrap, and `after` keeps the punctuation that follows
// a phrase on its last word's line. The scene sets --mark and --cover.
import React, { Fragment } from 'react';

import styles from './secret.module.css';

export default function Secret({ children, after = '' }) {
  const words = children.split(' ');
  const last = words.length - 1;
  return words.map((word, i) => (
    // The words of one phrase never change places.
    <Fragment key={i}>
      <span className={styles.keep}>
        <span className={styles.word} data-secret>{word}{i < last && '\u00a0'}</span>
        {i === last && after}
      </span>
      {i < last && <wbr />}
    </Fragment>
  ));
}
