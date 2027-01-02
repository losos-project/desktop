import Rows from "../../../website/src/search/Rows.js";

type Found = { label: string; pages: { title: string; to: string; detail: string }[] }[];

/** The page in the frame, in the wiki's own style, drawn with its own rows. */
export class Answer {
  constructor(
    private readonly address: (of: string) => string,
    private readonly styles: string[],
  ) {}

  static says(text: string): string {
    return Answer.html([], <p role="status">{text}</p>);
  }

  found(sections: Found): string {
    if (sections.length === 0) return Answer.html(this.links(), <p role="status">Nothing found</p>);
    const Link = ({ to, ...rest }: { to: string }) => <a href={this.address(to.slice(1))} target="_top" {...rest} />;
    return Answer.html(this.links(), <Rows sections={sections} Link={Link} />);
  }

  private links(): string[] {
    return this.styles.map(this.address);
  }

  private static html(styles: string[], body: unknown): string {
    const page = (
      <html lang="en">
        <head>
          <meta charset="utf-8" />
          <meta name="color-scheme" content="dark" />
          <title>Results</title>
          {styles.map((href) => <link rel="stylesheet" href={href} />)}
        </head>
        <body className="found-frame">{body}</body>
      </html>
    );
    return `<!doctype html>${page}`;
  }
}
