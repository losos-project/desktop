// The evening's two scrolls: a sentence about it that gets blacked out, and
// the router's log of it, which loses its trackers, its names and its rest.
import { bake, forStill } from '../bake';
import { step } from '../ease';

/** When the sentence's words, from the `first`, are marked and covered. */
export const tellAt = (first) => (i) => {
  const from = 0.06 + (first + i) * 0.035;
  return { '--mark': from, '--marking': 0.07, '--cover': from + 0.28, '--covering': 0.06, '--at': 0.4 };
};

/** When the log's `row` loses the name it holds, and the app that asked. */
export const hideAt = {
  name: (row) => () => ({
    '--mark': 0.485 + row * 0.009, '--marking': 0.035, '--cover': 0.51 + row * 0.009, '--covering': 0.04, '--at': 0.48,
  }),
  app: (row) => () => ({ '--cover': 0.75 + row * 0.009, '--covering': 0.04, '--at': 0.72 }),
};

// Where each of the log's four parts begins.
const turns = [0, 0.24, 0.48, 0.72, 1.2];

const logAt = (still) => (progress) => {
  const p = still ? turns.filter((t) => progress >= t).at(-1) + 0.2 : progress;
  const end = step(p, 0.88, 0.93);
  const part = (i) => {
    const come = i ? step(p, turns[i], turns[i] + 0.04) : 1;
    return [`part-${i}`, {
      opacity: come * (1 - step(p, turns[i + 1] - 0.04, turns[i + 1])),
      transform: `translateY(${(1 - come) * 36}px)`,
    }];
  };
  return {
    ...Object.fromEntries([0, 1, 2, 3].map(part)),
    'end-of-log': { opacity: end, transform: `translateY(${(1 - end) * 30}px)` },
  };
};

export const logMoves = bake(logAt(false)) + forStill(bake(logAt(true)));
