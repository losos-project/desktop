export type Page = { section: string; title: string; to: string; parts: { heading?: string; anchor?: string; lines: string[] }[] };
type Built = { styles: string[]; pages: Page[] };

enum Keep {
  Index = 300_000,
  /** How long an index that the site did not give again is still used. */
  Failure = 60_000,
}

/** The index the wiki is built with (website/search-index.js). */
export class Index {
  private built: Built | undefined;
  private until = 0;
  private running: Promise<Built> | undefined;

  constructor(private readonly site: URL) {}

  /** The address of a file or page of the wiki. */
  address(of: string): URL {
    return new URL(of, this.site);
  }

  async read(): Promise<Built> {
    if (this.built && Date.now() < this.until) return this.built;
    this.running ??= this.load();
    try {
      this.built = await this.running;
      this.until = Date.now() + Keep.Index;
    } catch (error) {
      if (!this.built) throw error;
      console.error(`wiki-search: an older index, because ${error}`);
      this.until = Date.now() + Keep.Failure;
    } finally {
      this.running = undefined;
    }
    return this.built;
  }

  private async load(): Promise<Built> {
    const answer = await fetch(this.address("search-index.json"), { signal: AbortSignal.timeout(10_000) });
    if (!answer.ok) throw new Error(`the wiki answered ${answer.status}`);
    return (await answer.json()) as Built;
  }
}
