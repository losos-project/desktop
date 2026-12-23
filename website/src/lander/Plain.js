// The page in a browser that has neither scroll timelines nor JavaScript:
// nothing can move, so every caption is laid out one below the other instead
// of waiting for its turn.
import React from 'react';

import desk from './desk/desk.module.css';
import evening from './evening/evening.module.css';
import motion from './motion.module.css';
import reach from './river/reach.module.css';
import swimmer from './river/swimmer.module.css';

const all = (...names) => names.map((name) => `.${name}`).join(',');

const rules = `@supports not (animation-timeline:view()){
.${motion.track}{height:auto}
.${motion.pin}{position:static;height:auto;padding-top:80px;padding-bottom:80px;container-type:normal}
.${desk.pin}{padding-left:var(--gutter)}
${all(desk.view, desk.words, evening.parts)}, .${evening.parts}>div{position:static;display:block;width:auto;height:auto}
.${desk.hour}, .${evening.parts}>div{--seen:1!important;opacity:1!important;transform:none!important}
.${desk.hour}, .${evening.parts}>div+div{margin-top:48px}
${all(desk.stage, swimmer.drive, reach.wake, evening.left)}{display:none}
}`;

export default function Plain() {
  return <noscript dangerouslySetInnerHTML={{ __html: `<style>${rules}</style>` }} />;
}
