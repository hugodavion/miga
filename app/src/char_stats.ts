// gcsim's final stats of each character's own build, shared by the cards and the sheet.
// Kept in memory until the next import or gcsim change.
import { useEffect, useState } from "react";
import { api, type CharacterStats } from "./api";

/** What gcsim answered for one character: its stats, or why there are none. */
export type StatsEntry = { stats: CharacterStats } | { error: unknown };

const cache = new Map<string, CharacterStats>();
const running = new Map<string, { generation: number; answer: Promise<CharacterStats> }>();
/** The pages to tell when a character's stats arrive, whoever asked for them. */
const listeners = new Set<(key: string, stats: CharacterStats) => void>();
/** Counts the accounts (or gcsim versions) seen, to recognise an answer from an earlier one. */
let generation = 0;

export const getCachedCharacterStats = (key: string): CharacterStats | undefined => cache.get(key);

/** Forgets every answer, including those still being computed. */
export function forgetCharacterStats() {
  generation += 1;
  cache.clear();
}

/** The character's stats: from memory, from the run already started for them, or from a new run. */
export function loadCharacterStats(key: string): Promise<CharacterStats> {
  const known = cache.get(key);
  if (known) return Promise.resolve(known);
  const current = running.get(key);
  if (current?.generation === generation) return current.answer;
  const mine = generation;
  // gcsim writes its result in one folder per character: a run of the previous
  // account must end before the new one starts, whatever its outcome.
  const before: Promise<unknown> = current ? current.answer.catch(() => {}) : Promise.resolve();
  const answer = before.then(() => api.gcsimCharacterStats(key));
  const entry = { generation: mine, answer };
  running.set(key, entry);
  const done = () => { if (running.get(key) === entry) running.delete(key); };
  answer.then((stats) => {
    done();
    if (mine !== generation) return;
    cache.set(key, stats);
    for (const tell of listeners) tell(key, stats);
  }, done);
  return answer;
}

const NONE: ReadonlyMap<string, StatsEntry> = new Map();

/** Stats of `keys`, asked one character after the other; a missing key is still to come.
 *  Starts over when `view` (the imported account) changes. */
export function useRosterStats(keys: string[], view: unknown): ReadonlyMap<string, StatsEntry> {
  const [state, setState] = useState<{ view: unknown; entries: ReadonlyMap<string, StatsEntry> }>({ view, entries: NONE });
  const list = keys.join(",");
  useEffect(() => {
    let live = true;
    const all = list ? list.split(",") : [];
    const entries = new Map<string, StatsEntry>();
    const show = () => setState({ view, entries: new Map(entries) });
    for (const key of all) {
      const stats = cache.get(key);
      if (stats) entries.set(key, { stats });
    }
    show();
    // The sheet may get stats the queue failed to get: the card then shows them too.
    const tell = (key: string, stats: CharacterStats) => {
      if (!all.includes(key)) return;
      entries.set(key, { stats });
      show();
    };
    listeners.add(tell);
    (async () => {
      for (const key of all) {
        if (entries.has(key)) continue;
        try {
          await loadCharacterStats(key);
          if (!live) return;
        } catch (error) {
          if (!live) return;
          entries.set(key, { error });
          // Without gcsim every other call would fail the same way.
          if ((error as { code?: string } | null)?.code === "notInstalled") {
            for (const k of all) if (!entries.has(k)) entries.set(k, { error });
          }
          show();
        }
      }
    })();
    return () => { live = false; listeners.delete(tell); };
  }, [list, view]);
  // Answers of the previous account are not shown, not even for one frame.
  return state.view === view ? state.entries : NONE;
}
