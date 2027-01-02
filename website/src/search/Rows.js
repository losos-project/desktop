// What the search lists, drawn as derisk's search draws it
// (derisk-gpui-shell's palette/rows.rs and row.rs). Without hooks and without
// anything of Docusaurus's, because the function that answers without
// JavaScript (tools/wiki-search) draws its answer with it too.
//
// `picked` is the key of the row Enter opens. Where nothing can be picked,
// because no script runs, it is left out, and the rows are plain links.

/** The keys of the rows from top to bottom, with what each one is. */
export function rows(sections, open) {
  return sections.flatMap((section) => {
    const pages = section.pages.map((page) => ({ key: page.to, page, section: section.label }));
    if (!open) return pages;
    const folded = !open.has(section.label);
    return [{ key: section.label, folds: section.label, folded }, ...(folded ? [] : pages)];
  });
}

const option = (key, picked) =>
  picked === undefined ? {} : { id: `found ${key}`.replace(/\s/g, '-'), role: 'option', 'aria-selected': key === picked, tabIndex: -1 };

function Page({ page, Link, picked }) {
  return (
    <Link className="found-row" to={page.to} {...option(page.to, picked)}>
      <span className="found-icon found-icon--page" />
      <span className="found-title">{page.title}</span>
      {page.detail && <span className="found-detail">{page.detail}</span>}
    </Link>
  );
}

/** A section that opens in place, as a group of derisk's search does. */
function Fold({ section, open, onFold, Link, picked }) {
  const { label, pages } = section;
  return (
    <details className="found-fold" open={open?.has(label)}>
      <summary
        className="found-row"
        onClick={onFold && ((event) => { event.preventDefault(); onFold(label); })}
        {...option(label, picked)}
      >
        <span className="found-icon found-icon--section" />
        <span className="found-title">{label}</span>
        <span className="found-detail">{String(pages.length)}</span>
        <span className="found-arrow" />
      </summary>
      {pages.map((page) => <Page key={page.to} page={page} Link={Link} picked={picked} />)}
    </details>
  );
}

/** Every section folded, where `open` has the open ones; else what was found. */
export default function Rows({ sections, folds, ...rest }) {
  if (folds) return sections.map((section) => <Fold key={section.label} section={section} {...rest} />);
  return sections.map((section) => (
    <section key={section.label} aria-label={section.label}>
      <div className="found-heading" aria-hidden="true">{section.label}</div>
      {section.pages.map((page) => <Page key={page.to} page={page} {...rest} />)}
    </section>
  ));
}
