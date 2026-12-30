// The counts. The service holds them in memory. Every minute it saves them to
// the cache, which a restart reads them back from, and from there on to the
// database, where they stay, at most once an hour: the database is free only
// while it stands still most of the time. Saving merges both ways: a cache that
// lost its data gets it back, and two services that run at once during an
// update do not write over each other.

import { Sketch } from "./sketch.ts";
import type { Entry, Store } from "./store.ts";

/** A count's name, and the seconds the store keeps it for. */
export type Kept = [key: string, seconds: string];

// What the cache holds for as long as the database need not be asked again.
const RESTS = "database-rests";
const REST_SECONDS = 3600;

export class Counts {
  private readonly sketches = new Map<string, Sketch>();
  private last: Promise<void> = Promise.resolve();
  private readonly cache?: Store;
  private readonly database?: Store;
  // Whether anyone was counted since the database was last asked, and when
  // it may be asked again.
  private news = false;
  private next = 0;

  constructor(cache?: Store, database?: Store) {
    this.cache = cache;
    this.database = database;
  }

  add(keys: string[], id: string): void {
    this.news = true;
    for (const key of keys) this.of(key).add(id);
  }

  size(key: string): number {
    return this.sketches.get(key)?.size() ?? 0;
  }

  // Exchange the counts named in `kept` with the cache and, when it is time
  // or the service is stopping, the database. All others are forgotten: they
  // are of days and months gone by.
  save(kept: Kept[], stopping = false): Promise<void> {
    this.last = this.last.then(() => this.exchange(kept, stopping));
    return this.last;
  }

  private async exchange(kept: Kept[], stopping: boolean): Promise<void> {
    const names = kept.map(([key]) => key);
    for (const key of this.sketches.keys()) if (!names.includes(key)) this.sketches.delete(key);
    const cached = await this.read(this.cache, [...names, RESTS]);
    const due = stopping ? this.news : !cached?.[names.length] && Date.now() >= this.next;
    const rests = due && (await this.record(kept, names));
    if (cached) await this.write(this.cache, kept, cached, rests ? [[RESTS, `${REST_SECONDS}`, "1"]] : []);
  }

  // Exchange with the database, and tell whether that worked.
  private async record(kept: Kept[], names: string[]): Promise<boolean> {
    this.news = false;
    const stored = await this.read(this.database, names);
    const done = stored !== null && (await this.write(this.database, kept, stored));
    if (done) this.next = Date.now() + REST_SECONDS * 1000;
    else this.news = true;
    return done;
  }

  // Take in what a store has. One that does not answer changes nothing here.
  private async read(store: Store | undefined, names: string[]): Promise<(string | null)[] | null> {
    if (!store) return null;
    try {
      const values = await store.get(names);
      values.forEach((text, at) => {
        if (text && names[at] !== RESTS) this.of(names[at]).merge(Sketch.parse(text));
      });
      return values;
    } catch (error) {
      console.warn(`the counts were not read back: ${(error as Error).message}`);
      return null;
    }
  }

  // Give a store the counts it does not have as they are here.
  private async write(store: Store | undefined, kept: Kept[], stored: (string | null)[], more: Entry[] = []): Promise<boolean> {
    const changed = kept.flatMap(([key, seconds], at): Entry[] => {
      const value = this.sketches.get(key)?.toString();
      return value && value !== stored[at] ? [[key, seconds, value]] : [];
    });
    try {
      if (changed.length + more.length) await store?.set([...changed, ...more]);
      return true;
    } catch (error) {
      console.warn(`the counts were not saved: ${(error as Error).message}`);
      return false;
    }
  }

  private of(key: string): Sketch {
    const sketch = this.sketches.get(key) ?? new Sketch();
    this.sketches.set(key, sketch);
    return sketch;
  }
}
