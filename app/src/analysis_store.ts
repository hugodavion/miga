// Persistent state for gcsim install / sync / analysis across page switches.
// Keeps the chosen mode ("current" vs "potential") and live progress alive in the
// background when the player navigates to Home or Roster.
import { listen } from "@tauri-apps/api/event";
import { useSyncExternalStore } from "react";

export type BusyKind = "install" | "sync" | "analyze" | null;

export interface AnalysisUiState {
  potential: boolean;
  maxLevels: boolean;
  busy: BusyKind;
  /** Which tab ("current" vs "potential") triggered the active analysis, if any. */
  busyPotential: boolean | null;
  startedAt: number | null;
  progress: { done: number; total: number } | null;
  error: string | null;
  /** Bumped each time a background action completes so Gcsim refreshes its saved data. */
  epoch: number;
}

let state: AnalysisUiState = {
  potential: sessionStorage.getItem("teams-potential") === "1",
  maxLevels: true,
  busy: null,
  busyPotential: null,
  startedAt: null,
  progress: null,
  error: null,
  epoch: 0,
};

const listeners = new Set<() => void>();
const emit = () => listeners.forEach((f) => f());
const patch = (p: Partial<AnalysisUiState>) => {
  state = { ...state, ...p };
  emit();
};

let listening = false;
function ensureProgressListener() {
  if (listening) return;
  listening = true;
  listen<{ done: number; total: number }>("gcsim-progress", (e) => {
    if (state.busy !== "analyze") return;
    const prev = state.progress;
    // Keep progress strictly monotonic even when worker threads emit out of order.
    const done = prev && prev.total === e.payload.total
      ? Math.max(prev.done, e.payload.done)
      : e.payload.done;
    patch({ progress: { done, total: e.payload.total } });
  }).catch(() => { listening = false; });
}

export function setPotentialMode(potential: boolean) {
  sessionStorage.setItem("teams-potential", potential ? "1" : "0");
  patch({ potential });
}

export function setMaxLevelsMode(maxLevels: boolean) {
  sessionStorage.setItem("teams-max-levels", maxLevels ? "1" : "0");
  patch({ maxLevels });
}

export function setAnalysisError(error: string | null) {
  patch({ error });
}

/** Runs an install / sync / analyze action in the background without losing state on page switch. */
export function runAnalysisAction(
  what: Exclude<BusyKind, null>,
  fn: () => Promise<unknown>,
  formatError: (e: unknown) => string,
  forPotential: boolean | null = null,
) {
  if (state.busy) return;
  if (what === "analyze") ensureProgressListener();
  patch({ busy: what, busyPotential: forPotential, startedAt: what === "analyze" ? Date.now() : null, error: null, progress: null });
  fn()
    .then(() => patch({ epoch: state.epoch + 1 }))
    .catch((e) => patch({ error: formatError(e) }))
    .finally(() => patch({ busy: null, busyPotential: null, startedAt: null, progress: null }));
}

const subscribe = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f); }; };

export function useAnalysisStore(): AnalysisUiState {
  return useSyncExternalStore(subscribe, () => state);
}
