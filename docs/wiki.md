# The wiki

These pages are the wiki: `docs/` holds the text and `website/` makes a site
of it with [Docusaurus](https://docusaurus.io). The same pages are on every
machine, without a network, as its handbook.

Everything here works without JavaScript. The sidebar's sections are
`<details>` elements, which the browser opens and closes itself, and only the
section of the page you read is open at first.

## The search

Press **Ctrl+K** or **/**, or use the button at the top. It looks and behaves
like [derisk's search](command-palette.md): the same field, groups that open in
place, icons and keys. The order of what it finds is worked out the same way
too (`website/src/search/find.js`).

The site is built with a list of every page, heading and line
(`website/search-index.js`). The browser loads it when the search is first
opened and does the searching, so what you type stays on your computer.

### Without JavaScript

The button is then a link to the search page. It has the same field, and below
it every article, in groups that open. Press Enter to search.

Without JavaScript the browser cannot search by itself, so the form sends the
words to a small program of ours, a
[Neon Function](https://neon.com/docs/compute/functions/overview)
(`tools/wiki-search/function/`), and its answer appears under the field. It
reads the same list, which the site has as `search-index.json`, and runs the
same code.

- It has no database, and writes down neither the words nor who sent them. The
  words are not part of the address, so they are in no list of visited pages.
  Neon sees the caller's address, as GitHub does.
- It stops a caller after 120 requests in a minute.
- It has a Neon project of its own, so searches cannot use up what the
  [list of signed releases](releases.md) needs.
- When it is down, the articles below the field are still there.

The handbook on a machine never asks it. There the search works with
JavaScript, and the list of articles without.

### Changing the function

Nothing deploys it by itself. After a change to it or to
`website/src/search/`, `tools/wiki-search/build function.zip` makes the file
that is deployed as `search` on the main branch of the Neon project
`losos-desktop-wiki-search`. Its setting `SITE` is the wiki's address, with a
slash at the end. As with the list of releases, the variables in which Neon
gives a function its database's password hold a word of no use.

`website/search-address.txt` has the function's address. A fork deploys its
own and writes that address there.
