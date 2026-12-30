// The counts. The service holds them in memory and saves them to the store,
// which a restart of the service reads them back from. Saving merges both
// ways: a store that lost its data gets it back from here, and two services
// that run at once during an update do not write over each other.

import { Sketch } from "./sketch.ts";
import type { Store } from "./store.ts";

/** A count's name, and the seconds the store keeps it for. */
export type Kept = [key: string, seconds: string];

export class Counts {
  private readonly sketches = new Map<string, Sketch>();
  private last: Promise<void> = Promise.resolve();
  private readonly store?: Store;

  constructor(store?: Store) {
    this.store = store;
  }

  add(keys: string[], id: string): void {
    for (const key of keys) this.of(key).add(id);
  }

  size(key: string): number {
    return this.sketches.get(key)?.size() ?? 0;
  }

  // Exchange the counts named in `kept` with the store and forget all others,
  // which are of days and months gone by. A store that does not answer
  // changes nothing here.
  save(kept: Kept[]): Promise<void> {
    this.last = this.last.then(() => this.exchange(kept)).catch((error: Error) => {
      console.warn(`the counts were not saved: ${error.message}`);
    });
    return this.last;
  }

  private async exchange(kept: Kept[]): Promise<void> {
    const names = kept.map(([key]) => key);
    for (const key of this.sketches.keys()) if (!names.includes(key)) this.sketches.delete(key);
    if (!this.store) return;
    const stored = await this.store.get(names);
    const changed: [...Kept, value: string][] = [];
    kept.forEach(([key, seconds], at) => {
      const text = stored[at];
      if (text) this.of(key).merge(Sketch.parse(text));
      const value = this.sketches.get(key)?.toString();
      if (value && value !== text) changed.push([key, seconds, value]);
    });
    if (changed.length) await this.store.set(changed);
  }

  private of(key: string): Sketch {
    const sketch = this.sketches.get(key) ?? new Sketch();
    this.sketches.set(key, sketch);
    return sketch;
  }
}
