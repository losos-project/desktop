// The search itself, with JavaScript: a field and what it finds while one
// types, picked with the keys derisk's search has (derisk-gpui-shell's
// palette/keys.rs). Nothing typed leaves the browser.
import React, { useEffect, useMemo, useRef, useState } from 'react';
import Link from '@docusaurus/Link';
import { useHistory } from '@docusaurus/router';
import useBaseUrl from '@docusaurus/useBaseUrl';
import { usePluginData } from '@docusaurus/useGlobalData';

import { find } from './find';
import Rows, { rows } from './Rows';

/** The index, once the search is first opened. */
function usePages() {
  const [pages, setPages] = useState([]);
  useEffect(() => {
    let wanted = true;
    import('@generated/search-index/default/pages.json').then((loaded) => wanted && setPages(loaded.default));
    return () => { wanted = false; };
  }, []);
  return pages;
}

function keys(row, closes) {
  const does = row?.folds ? (row.folded ? '➡ open' : '⬅ fold') : 'Enter open';
  return ['⬆⬇ select', row && does, closes && 'Esc close'].filter(Boolean);
}

export default function Palette({ onClose }) {
  const { groups } = usePluginData('landing-data');
  const pages = usePages();
  const history = useHistory();
  const base = useBaseUrl('/');
  const list = useRef(null);
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState(() => new Set());
  const [at, setAt] = useState(0);

  const typed = query.trim() !== '';
  const sections = useMemo(() => (typed ? find(pages, query) : groups), [typed, pages, query, groups]);
  const listed = rows(sections, typed ? undefined : open);
  const row = listed[Math.min(at, listed.length - 1)];

  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [row?.key, open]);

  const fold = (label) => {
    setAt(rows(sections, open).findIndex((one) => one.folds === label));
    setOpen((was) => new Set(was.has(label) ? [...was].filter((one) => one !== label) : [...was, label]));
  };

  const press = (event) => {
    const step = (by) => setAt((listed.indexOf(row) + by + listed.length) % listed.length);
    const end = event.target.selectionStart === query.length;
    const does = {
      ArrowDown: () => step(1),
      ArrowUp: () => step(-1),
      Tab: () => step(event.shiftKey ? -1 : 1),
      n: event.ctrlKey && (() => step(1)),
      p: event.ctrlKey && (() => step(-1)),
      ArrowRight: end && row?.folds && row.folded && (() => fold(row.folds)),
      ArrowLeft: !typed && row && (!row.folds || !row.folded) && (() => fold(row.folds ?? row.section)),
      Enter: () => {
        if (row?.folds) fold(row.folds);
        else if (row) {
          history.push(`${base}${row.page.to.slice(1)}`);
          onClose?.();
        }
      },
    }[event.key];
    if (!does || event.nativeEvent.isComposing || listed.length === 0) return;
    event.preventDefault();
    does();
  };

  return (
    <div className="palette">
      <input
        className="palette-field"
        type="text"
        role="combobox"
        aria-label="Search"
        aria-expanded="true"
        aria-controls="found"
        aria-activedescendant={row && `found ${row.key}`.replace(/\s/g, '-')}
        placeholder="Search the wiki"
        autoComplete="off"
        spellCheck="false"
        autoFocus
        value={query}
        onChange={(event) => { setQuery(event.target.value); setAt(0); }}
        onKeyDown={press}
      />
      <div className="palette-list" id="found" role="listbox" aria-label="Results" ref={list} onClick={(event) => event.target.closest('a') && onClose?.()}>
        <Rows sections={sections} folds={!typed} open={open} onFold={fold} Link={Link} picked={row?.key ?? ''} />
        {typed && pages.length > 0 && sections.length === 0 && <p role="status">Nothing found</p>}
      </div>
      <div className="palette-keys" aria-hidden="true">{keys(row, onClose).map((key) => <span key={key}>{key}</span>)}</div>
    </div>
  );
}
