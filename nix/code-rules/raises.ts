// Compares two states of a baseline and names what went up. Nothing may:
// not a count, not an entry, not an exclusion.
import type { Listing } from "./history.ts";

type Totals = Record<string, number>;

export class Raises {
  private static flat(listing: Listing): Map<string, number> {
    const flat = new Map<string, number>();
    for (const [path, value] of Object.entries(listing)) {
      if (typeof value === "number") flat.set(`${path}\n`, value);
      else for (const [rule, count] of Object.entries(value)) flat.set(`${path}\n${rule}`, count);
    }
    return flat;
  }

  /** Entries of `now` above `before`. A renamed file may keep the entry it
   *  had under its former name. */
  static perFile(before: Listing, now: Listing, formerName: (path: string) => string | undefined): string[] {
    const was = Raises.flat(before);
    const raised: string[] = [];
    for (const [key, count] of Raises.flat(now)) {
      const [path = "", rule = ""] = key.split("\n");
      const former = formerName(path);
      const allowed = Math.max(was.get(key) ?? 0, former ? (was.get(`${former}\n${rule}`) ?? 0) : 0);
      if (count > allowed) raised.push(`${path}: ${count}${rule && ` × ${rule}`}, was ${allowed}`);
    }
    return raised;
  }

  static totals(listings: Listing[]): Totals {
    const totals: Totals = {};
    for (const listing of listings) {
      for (const [key, count] of Raises.flat(listing)) {
        const rule = key.split("\n")[1] ?? "";
        totals[rule] = (totals[rule] ?? 0) + count;
      }
    }
    return totals;
  }

  /** Rules of `known` whose total went up. A rule not known before may
   *  come in with whatever it found. */
  static perRule(before: Totals, now: Totals, known: string[]): string[] {
    return Object.entries(now)
      .filter(([rule, count]) => known.includes(rule) && count > (before[rule] ?? 0))
      .map(([rule, count]) => `${count} × ${rule} in all, was ${before[rule] ?? 0}`);
  }

  static exclusions(before: string[], now: string[]): string[] {
    return now.filter((pattern) => !before.includes(pattern)).map((pattern) => `exclusion added: ${pattern}`);
  }
}
