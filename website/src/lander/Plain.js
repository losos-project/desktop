// The page without JavaScript: nothing is held or drawn, so every caption is
// laid out one below the other instead of waiting for its turn.
import React from 'react';

import desk from './desk/desk.module.css';
import evening from './evening/evening.module.css';
import river from './river/river.module.css';

const all = (...names) => names.map((name) => `.${name}`).join(',');

const rules = `
${all(desk.track, evening.sentence, evening.log)}{height:auto}
${all(desk.pin, evening.pin)}{position:static;height:auto;padding-top:80px;padding-bottom:80px}
.${desk.pin}{padding-left:var(--gutter)}
${all(desk.words, desk.hour, evening.parts)}, .${evening.parts}>div{position:static;display:block;width:auto;height:auto;visibility:visible}
.${desk.hour}, .${evening.parts}>div+div{margin-top:48px}
${all(desk.stage, river.fish, river.scene, river.below, river.above, evening.left)}{display:none}
.${river.stretch}{min-height:0;padding:80px 0}
`;

export default function Plain() {
  return <noscript dangerouslySetInnerHTML={{ __html: `<style>${rules}</style>` }} />;
}
