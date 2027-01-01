// Who a commit belongs to (people.json). The owner's own commits are known by
// name: some have a private address, which must not be written down here, and
// some one that an agent made up. The number in 12345678+matus is a
// stranger's account, whom GitHub then listed as a contributor.

export type Listed = { owner: string; names: string[]; bots: string[] };

/** Gives the owner the commits of bots, and those under an old address. */
export class People {
  private readonly owner: string;
  private readonly names: ReadonlySet<string>;
  private readonly bots: ReadonlySet<string>;

  constructor(listed: Listed) {
    this.owner = listed.owner;
    this.names = new Set(listed.names);
    this.bots = new Set(listed.bots.map((address) => address.toLowerCase()));
  }

  isBot(address: string): boolean {
    return this.bots.has(address.toLowerCase());
  }

  isOwner(name: string): boolean {
    return this.names.has(name.trim());
  }

  /** An author line's `Name <address> time zone`, with the owner's name. */
  signature(line: string): string {
    const parts = line.match(/^(.*)<([^>]*)>( \S+ \S+)$/);
    if (!parts || !(this.isOwner(parts[1]) || this.isBot(parts[2]))) return line;
    return this.owner + parts[3];
  }
}
