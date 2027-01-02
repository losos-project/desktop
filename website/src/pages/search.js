// The search on a page of its own, where the button in the top bar leads
// without JavaScript. The form then goes to a function of ours
// (tools/wiki-search), whose answer is drawn in the frame under the field.
// Every article is listed below it, so the page is of use when the function
// does not answer.
import React from 'react';
import Link from '@docusaurus/Link';
import Layout from '@theme/Layout';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';
import useIsBrowser from '@docusaurus/useIsBrowser';
import { usePluginData } from '@docusaurus/useGlobalData';

import Palette from '../search/Palette';
import Rows from '../search/Rows';

// What the frame has until Enter is pressed.
const waiting =
  '<meta name="color-scheme" content="dark"><body style="font: 12.5px Inter, system-ui, sans-serif; margin: 6px 4px">Press Enter to search';

function Form() {
  const { siteConfig } = useDocusaurusContext();
  const { groups } = usePluginData('landing-data');
  return (
    <div className="palette">
      <form action={siteConfig.customFields.search} method="post" target="found" rel="noreferrer">
        <input
          className="palette-field"
          type="text"
          name="q"
          aria-label="Search"
          placeholder="Search the wiki"
          maxLength={100}
          autoComplete="off"
          spellCheck="false"
          required
          autoFocus
        />
      </form>
      <iframe className="palette-frame" name="found" title="Results" srcDoc={waiting} />
      <div className="palette-list">
        <Rows sections={groups} folds Link={Link} />
      </div>
    </div>
  );
}

export default function Search() {
  const scripted = useIsBrowser();
  return (
    <Layout title="Search" description="Search the LosOS Desktop wiki">
      <main className="search-page">{scripted ? <Palette /> : <Form />}</main>
    </Layout>
  );
}
