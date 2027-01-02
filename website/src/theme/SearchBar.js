// The search button in the top bar, which opens the search over the page as
// derisk's does. It is a link to the search page (src/pages/search.js), which
// is where it leads without JavaScript.
import React, { useEffect, useRef, useState } from 'react';
import Link from '@docusaurus/Link';

import Palette from '../search/Palette';

const typing = (element) => element?.closest('input, textarea, select, [contenteditable]');

export default function SearchBar() {
  const dialog = useRef(null);
  const button = useRef(null);
  const [open, setOpen] = useState(false);

  // On the search page the field is there already.
  const show = () => {
    const field = document.querySelector('.search-page .palette-field');
    if (field) field.focus();
    else setOpen(true);
  };

  useEffect(() => {
    if (!open) return;
    const { left, top, width } = button.current.getBoundingClientRect();
    dialog.current.style.setProperty('--from-x', `${left + width / 2}px`);
    dialog.current.style.setProperty('--from-y', `${top}px`);
    dialog.current.showModal();
  }, [open]);

  useEffect(() => {
    const press = (event) => {
      const asked = event.key === 'k' ? event.ctrlKey || event.metaKey : event.key === '/' && !typing(event.target);
      if (!asked || event.altKey) return;
      event.preventDefault();
      show();
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, []);

  return (
    <>
      <Link
        ref={button}
        to="/search"
        className="search-button"
        aria-label="Search"
        aria-keyshortcuts="Control+K /"
        onClick={(event) => {
          if (event.ctrlKey || event.metaKey || event.shiftKey) return;
          event.preventDefault();
          show();
        }}
      />
      {open && (
        <dialog
          ref={dialog}
          className="palette-dialog"
          aria-label="Search"
          onClose={() => setOpen(false)}
          onClick={(event) => event.target === dialog.current && dialog.current.close()}
        >
          <Palette onClose={() => dialog.current.close()} />
        </dialog>
      )}
    </>
  );
}
