// A section of the sidebar: an accordion, as derisk's apps fold theirs, closed
// unless the open page is in it. It is a <details>, which a browser opens
// without JavaScript; Docusaurus's own section needs a script for that.
import React, { useEffect, useState } from 'react';
import { ThemeClassNames } from '@docusaurus/theme-common';
import { isActiveSidebarItem } from '@docusaurus/plugin-content-docs/client';
import DocSidebarItems from '@theme/DocSidebarItems';

export default function DocSidebarItemCategory({ item, onItemClick, activePath, level }) {
  const active = isActiveSidebarItem(item, activePath);
  const [open, setOpen] = useState(active);

  // Following a link to a page of another section opens that section.
  useEffect(() => {
    if (active) setOpen(true);
  }, [active, activePath]);

  return (
    <li className={`${ThemeClassNames.docs.docSidebarItemCategory} menu__list-item`}>
      <details open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
        <summary className="menu__link">{item.label}</summary>
        <ul className="menu__list">
          <DocSidebarItems
            items={item.items}
            onItemClick={onItemClick}
            activePath={activePath}
            level={level + 1}
          />
        </ul>
      </details>
    </li>
  );
}
