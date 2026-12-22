// The page's pictures as inline styles. A stylesheet names its pictures by a
// path from the site's root, which the offline copy, opened as a file, does
// not have; an import here is addressed from the page itself.
import fish from './img/fish.webp';
import palette from './img/palette.webp';
import store from './img/store.webp';
import tiled from './img/tiled.webp';

const picture = (file) => ({ backgroundImage: `url(${file})` });

/** Twelve frames of one stroke of the salmon's tail, one above the other. */
export const salmon = picture(fish);
/** The installed desktop, and the palette and the Store on it. */
export const desktop = picture(tiled);
export const search = picture(palette);
export const apps = picture(store);
