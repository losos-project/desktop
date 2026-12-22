// The working day at the desk: what is said at each hour, and the light.
import { clamp, mix, ramp } from '../scroll';
import { brand, isLight, tone } from '../palette';

const { ground, ink, accent, stripe, sunk, line } = brand;

/**
 * Each hour the scene rests at, as minutes since midnight. The first five
 * look at the desktop taken apart, the next five at the monitor it lands on,
 * and the last, which says nothing, is the room going dark.
 */
export const hours = [
  { at: 545, title: 'It looks like one computer', text: 'Now look closer. The risky parts of your PC run in separate machines, and the desktop is only where they meet.' },
  { at: 565, title: 'Lift the desktop off', text: "What you see is the top sheet: windows, and one bar along the top. A window from another machine keeps that machine’s colour, so you can tell where it came from." },
  { at: 590, title: 'Apps sit on their own sheet', text: 'Flathub apps share one machine. The Agent has another. Label a machine red and its windows reach the internet, but not your printer, your router or anything else you own.' },
  { at: 620, title: 'Hardware gets a guard each', text: "A colleague hands you a USB stick. A small machine with no network opens it, and only the files come across. The Wi-Fi card and the USB ports have guards of their own.", to: '/hypervisor', link: 'How the machines work' },
  { at: 650, title: "What’s left is very little", text: 'The host keeps the kernel, the desktop and the keyboard. It is read-only, and every block of it is checked as it is read.' },
  { at: 680, title: 'Put back together, it is just your desk', text: 'Open one window and it fills the screen. Open four and they share it, with nothing hidden behind anything else.' },
  { at: 760, title: "You can’t remember where you put it", text: 'Super and Space finds apps, settings and files, by name or by the words inside. It works offline.' },
  { at: 850, title: 'You try out an app', text: 'The Store has everything on Flathub. Those apps open on your desktop like the rest, and never run on it.' },
  { at: 990, title: 'You send someone a screenshot', text: 'Passwords, keys, card numbers and email addresses are blacked out before the picture is saved. A name or a face stays, so look before you post.', to: '/screenshots', link: 'What is blacked out' },
  { at: 1200, title: 'You play something', text: 'Indexing, backups and updates stop while a game is open. They carry on where they left off when you quit.' },
  { at: 1330 },
];

/** The first hour spent at the monitor rather than over the sheets. */
export const seated = 5;

const shades = {
  wall: [tone(ink, stripe, 0.3), tone(ink, stripe, 0.12), tone(ink, stripe, 0.6), tone(ground, accent, 0.52), tone(ground, accent, 0.18), ground],
  high: [accent, tone(accent, stripe, 0.4), accent, tone(ground, accent, 0.42), sunk, ground],
  low: [ink, tone(ink, stripe, 0.4), tone(ink, stripe, 0.2), stripe, tone(ground, accent, 0.4), sunk],
  hills: [tone(accent, ground, 0.12), tone(accent, ground, 0.05), tone(accent, ground, 0.2), tone(ground, accent, 0.36), tone(ground, accent, 0.2), tone(ground, accent, 0.08)],
  desk: [tone(line, accent, 0.3), tone(line, accent, 0.4), tone(line, accent, 0.25), line, tone(sunk, line, 0.7), sunk],
};
const lit = [545, 780, 990, 1140, 1250, 1330];

/** One part of the room's colour at a minute of the day. */
export function light(part, minute) {
  const i = clamp(lit.findIndex((m) => m >= minute), 1, lit.length - 1);
  const last = minute > lit[lit.length - 1];
  return tone(shades[part][i - 1], shades[part][i], last ? 1 : ramp(minute, lit[i - 1], lit[i]));
}

/** The colour the words take against the wall. */
export const wordsAt = (minute) => (isLight(light('wall', minute)) ? ground : ink);

/** A minute of the day as a clock shows it. */
export function clock(minute) {
  const pad = (v) => String(Math.floor(v)).padStart(2, '0');
  return `${pad((minute / 60) % 24)}:${pad(minute % 60)}`;
}

/**
 * Where a scroll position (0 to 1) falls: the hour rested at, how far time
 * has run on from it to the next, and the minute that makes it.
 */
export function moment(progress, run) {
  const spot = progress * (hours.length - 1);
  const hour = Math.min(hours.length - 2, Math.floor(spot));
  const on = run(spot - hour);
  return { spot, hour, on, minute: mix(hours[hour].at, hours[hour + 1].at, on) };
}
