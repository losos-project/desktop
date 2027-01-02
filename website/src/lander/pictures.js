// The page's pictures as inline styles. A stylesheet names its pictures by a
// path from the site's root, which the offline copy, opened as a file, does
// not have; an import here is addressed from the page itself.
import fish from './img/fish.webp';
import palette from './img/palette.webp';
import shared from './img/shared.webp';
import store from './img/store.webp';
import terminal from './img/terminal.webp';
import tiled from './img/tiled.webp';

const picture = (file) => ({ backgroundImage: `url(${file})` });

/** Twelve frames of one stroke of the salmon's tail, one above the other. */
export const salmon = picture(fish);
/**
 * Screenshots of the installed desktop, each 16:10: four windows, the palette,
 * the Store, a terminal, and that terminal in a screenshot that was shared.
 */
export const desktop = picture(tiled);
export const search = picture(palette);
export const apps = picture(store);
export const secrets = picture(terminal);
export const covered = picture(shared);
