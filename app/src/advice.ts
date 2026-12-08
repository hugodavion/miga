// Advice tests (weapons, artifacts, sets, progression) shared by every screen: a
// result, a run in progress and its progress survive a change of tab or page. Results
// are also kept on disk by the backend and read back on first use, as long as they
// were measured with the current builds, rotations and gcsim release.
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import { api, type CharacterStats } from "./api";

export type AdviceKind = "weapons" | "artifacts" | "sets" | "farm" | "progression" | "solver";

export interface AdviceMode {
  potential?: boolean;
  maxLevels?: boolean;
  weaponLvl90?: boolean;
  onlyCharacter?: string;
  erFloors?: Record<string, number>;
}

export interface AdviceState<T> {
  result: T | null;
  /** Unix seconds of the measurement shown. */
  created: number | null;
  running: boolean;
  progress: { done: number; total: number } | null;
  error: unknown;
}

const empty: AdviceState<never> = { result: null, created: null, running: false, progress: null, error: null };
const states = new Map<string, AdviceState<unknown>>();
const asked = new Set<string>();
const charStatsCache = new Map<string, CharacterStats>();
const listeners = new Set<() => void>();
let anyRunning = false;

export function getCachedCharacterStats(key: string): CharacterStats | undefined {
  return charStatsCache.get(key);
}

export function setCachedCharacterStats(key: string, stats: CharacterStats) {
  charStatsCache.set(key, stats);
}

const normalizeErFloors = (floors?: Record<string, number>): Record<string, number> | undefined => {
  if (!floors) return undefined;
  const out: Record<string, number> = {};
  for (const [k, v] of Object.entries(floors)) {
    if (k && Number.isFinite(v) && v > 100) out[k] = Math.round(Math.min(400, Math.max(100, v)));
  }
  return Object.keys(out).length > 0 ? out : undefined;
};

const modeSuffix = (m?: AdviceMode) => {
  const pot = !!m?.potential;
  const maxLv = pot && !!m?.maxLevels;
  const w90 = m?.weaponLvl90 ?? maxLv;
  const only = m?.onlyCharacter ? `#${m.onlyCharacter}` : "";
  const floors = normalizeErFloors(m?.erFloors);
  const er = floors
    ? `#er=${Object.keys(floors).sort().map((k) => `${k}:${floors[k]}`).join(",")}`
    : "";
  return `${pot ? "p" : "c"}${maxLv ? "90" : ""}${w90 ? "w" : ""}${only}${er}`;
};
const keyOf = (kind: AdviceKind, entryId: string, mode?: AdviceMode) => `${kind}:${entryId}:${modeSuffix(mode)}`;
const notify = () => listeners.forEach((f) => f());
const set = (key: string, patch: Partial<AdviceState<unknown>>) => {
  states.set(key, { ...(states.get(key) ?? empty), ...patch });
  anyRunning = [...states.values()].some((s) => s.running);
  notify();
};

let listening = false;
function listenProgress() {
  if (listening) return;
  listening = true;
  listen<{ kind: AdviceKind; entryId: string; done: number; total: number }>("gcsim-advice-progress", (e) => {
    const prefix = `${e.payload.kind}:${e.payload.entryId}:`;
    for (const [k, st] of states.entries()) {
      if (k.startsWith(prefix) && st.running) set(k, { progress: { done: e.payload.done, total: e.payload.total } });
    }
  }).catch(() => { listening = false; });
}

const runners: Record<AdviceKind, (entryId: string, m?: AdviceMode) => Promise<unknown>> = {
  weapons: (id, m) => api.gcsimWeapons(id, !!m?.potential, !!m?.maxLevels, m?.onlyCharacter),
  artifacts: (id, m) => api.gcsimArtifacts(id, !!m?.potential, !!m?.maxLevels, m?.onlyCharacter),
  sets: (id, m) => api.gcsimSets(id, !!m?.potential, !!m?.maxLevels, m?.onlyCharacter),
  farm: (id, m) => api.gcsimFarmSets(id, !!m?.potential, !!m?.maxLevels, m?.onlyCharacter),
  solver: (id, m) => api.gcsimSolve(id, !!m?.potential, !!m?.maxLevels, m?.weaponLvl90, m?.onlyCharacter, normalizeErFloors(m?.erFloors)),
  progression: (id, m) => api.gcsimProgression(id, !!m?.potential, !!m?.maxLevels, m?.onlyCharacter),
};

/** Starts a test; its state is kept whatever screen is shown meanwhile. */
export function runAdvice(kind: AdviceKind, entryId: string, mode?: AdviceMode) {
  const key = keyOf(kind, entryId, mode);
  listenProgress();
  set(key, { running: true, progress: null, error: null });
  runners[kind](entryId, mode)
    .then((result) => set(key, { result, created: Math.floor(Date.now() / 1000) }))
    .catch((error) => set(key, { error }))
    .finally(() => set(key, { running: false, progress: null }));
}

function load(kind: AdviceKind, entryId: string, mode?: AdviceMode) {
  const key = keyOf(kind, entryId, mode);
  if (asked.has(key)) return;
  asked.add(key);
  api.gcsimSavedAdvice(kind, entryId, !!mode?.potential, !!mode?.maxLevels, mode?.weaponLvl90, mode?.onlyCharacter, normalizeErFloors(mode?.erFloors))
    .then((s) => { if (s && !states.get(key)?.result) set(key, { result: s.result, created: s.created }); })
    .catch(() => {});
}

/** Forgets every result: after a new import or a gcsim change they may be out of date. */
export function forgetAdvice() {
  states.clear();
  asked.clear();
  charStatsCache.clear();
  anyRunning = false;
  notify();
}

const subscribe = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f); }; };

/** The state of one test on one rotation, and whether any test is running. */
export function useAdvice<T>(kind: AdviceKind, entryId: string, mode?: AdviceMode): AdviceState<T> & { busy: boolean } {
  load(kind, entryId, mode);
  const key = keyOf(kind, entryId, mode);
  const state = useSyncExternalStore(subscribe, () => states.get(key) ?? empty) as AdviceState<T>;
  const busy = useSyncExternalStore(subscribe, () => anyRunning);
  return { ...state, busy };
}

/** True while any advice test (solver, weapons, sets, progression…) is running. */
export function useAnyAdviceRunning(): boolean {
  return useSyncExternalStore(subscribe, () => anyRunning);
}

/** Returns true if an advice tab already has a loaded result in memory for this team & mode. */
export function useHasAdviceResult(kind: AdviceKind, entryId: string, mode?: AdviceMode): boolean {
  const prefix = `${kind}:${entryId}:`;
  const exact = keyOf(kind, entryId, mode);
  return useSyncExternalStore(subscribe, () => {
    if (states.get(exact)?.result != null) return true;
    // Solver may be cached under weaponLvl90=true or false.
    if (kind === "solver") {
      for (const [k, st] of states.entries()) {
        if (k.startsWith(prefix) && !k.includes("#") && st.result != null) return true;
      }
    }
    return false;
  });
}
