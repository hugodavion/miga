// Advice tests (weapons, artifacts, sets, progression) shared by every screen: a
// result, a run in progress and its progress survive a change of tab or page. Results
// are also kept on disk by the backend and read back on first use, as long as they
// were measured with the current builds, rotations and gcsim release.
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";
import { api } from "./api";

export type AdviceKind = "weapons" | "artifacts" | "sets" | "progression" | "solver";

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
const listeners = new Set<() => void>();
let anyRunning = false;

const keyOf = (kind: AdviceKind, entryId: string) => `${kind}:${entryId}`;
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
    const key = keyOf(e.payload.kind, e.payload.entryId);
    if (states.get(key)?.running) set(key, { progress: { done: e.payload.done, total: e.payload.total } });
  }).catch(() => { listening = false; });
}

const runners: Record<AdviceKind, (entryId: string) => Promise<unknown>> = {
  weapons: api.gcsimWeapons,
  artifacts: api.gcsimArtifacts,
  sets: api.gcsimSets,
  solver: api.gcsimSolve,
  progression: api.gcsimProgression,
};

/** Starts a test; its state is kept whatever screen is shown meanwhile. */
export function runAdvice(kind: AdviceKind, entryId: string) {
  const key = keyOf(kind, entryId);
  listenProgress();
  set(key, { running: true, progress: null, error: null });
  runners[kind](entryId)
    .then((result) => set(key, { result, created: Math.floor(Date.now() / 1000) }))
    .catch((error) => set(key, { error }))
    .finally(() => set(key, { running: false, progress: null }));
}

function load(kind: AdviceKind, entryId: string) {
  const key = keyOf(kind, entryId);
  if (asked.has(key)) return;
  asked.add(key);
  api.gcsimSavedAdvice(kind, entryId)
    .then((s) => { if (s && !states.get(key)?.result) set(key, { result: s.result, created: s.created }); })
    .catch(() => {});
}

/** Forgets every result: after a new import or a gcsim change they may be out of date. */
export function forgetAdvice() {
  states.clear();
  asked.clear();
  anyRunning = false;
  notify();
}

const subscribe = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f); }; };

/** The state of one test on one rotation, and whether any test is running. */
export function useAdvice<T>(kind: AdviceKind, entryId: string): AdviceState<T> & { busy: boolean } {
  load(kind, entryId);
  const key = keyOf(kind, entryId);
  const state = useSyncExternalStore(subscribe, () => states.get(key) ?? empty) as AdviceState<T>;
  const busy = useSyncExternalStore(subscribe, () => anyRunning);
  return { ...state, busy };
}
