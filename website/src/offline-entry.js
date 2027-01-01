// The offline copy's entry (offline-start.js). Docusaurus loads the first
// page before it draws, but finds it by the address's path, and in the
// offline copy the page is behind the #. Its loader drops a text that arrives
// between React's render and mount, so a slow start left the page empty for
// good. This loads the page behind the # first.
import preload from '@docusaurus/core/lib/client/preload';

const [, route] = window.location.hash.split('#');

preload(route || '/').finally(() => require('@docusaurus/core/lib/client/clientEntry'));
