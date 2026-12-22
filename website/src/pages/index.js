// The site's front page (../lander). The pages of the documentation are
// ../../docs; docs/index.md, the overview, is served at /overview.
import React from 'react';
import Head from '@docusaurus/Head';
import Layout from '@theme/Layout';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';

import Lander from '../lander/Lander';

export default function Home() {
  const { siteConfig } = useDocusaurusContext();
  return (
    <Layout title="Home" description={siteConfig.tagline}>
      <Head>
        <html className="lander-page" />
      </Head>
      <Lander />
    </Layout>
  );
}
