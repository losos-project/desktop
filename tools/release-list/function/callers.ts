enum Limit {
  PerMinute = 120,
  Window = 60_000,
}

/** Counts each caller's requests in this minute. Nothing is written down. */
export class Callers {
  private counts = new Map<string, number>();
  private since = 0;

  /** Whether `address` may ask once more at the time `now`. */
  allows(address: string, now: number): boolean {
    if (now - this.since >= Limit.Window) {
      this.counts = new Map();
      this.since = now;
    }
    const caller = this.network(address);
    const count = (this.counts.get(caller) ?? 0) + 1;
    this.counts.set(caller, count);
    return count <= Limit.PerMinute;
  }

  // An IPv6 customer has a whole /64 to ask from.
  private network(address: string): string {
    return address.includes(":") ? address.split(":").slice(0, 4).join(":") : address;
  }
}
