import { invoke } from "@tauri-apps/api/core";
import type { Lang } from "./i18n";

export type Element = "anemo" | "geo" | "electro" | "dendro" | "hydro" | "pyro" | "cryo";
export type WeaponType = "sword" | "claymore" | "polearm" | "catalyst" | "bow";

// Account import (mirrors app/src-tauri/src/lib.rs and crates/miga-audit).
export interface WeaponRef { key: string; name: string; rarity: number | null; refinement: number }
export interface CharacterRow {
  key: string; name: string; known: boolean; element: Element | null; rarity: number | null;
  weaponType: WeaponType | null; constellation: number; weapon: WeaponRef | null;
  artifactCount: number;
}
export interface Issue {
  code: "unknownCharacter" | "unknownWeapon" | "unknownArtifactSet" | "weaponTypeMismatch";
  [k: string]: unknown;
}
/** One character exactly as exported (no computed value). */
export interface BuildView {
  level: number; ascension: number; constellation: number;
  talents: { auto: number; skill: number; burst: number };
  weapon: { key: string; level: number; ascension: number; refinement: number } | null;
  artifacts: {
    set: string; slot: "flower" | "plume" | "sands" | "goblet" | "circlet"; level: number; rarity: number;
    /** GOOD stat key; the value is not in the export. */
    mainStat: string;
    substats: [string, number][];
  }[];
}
export interface Progress { stars: number; maxStars: number; start: number | null; end: number | null }
export interface Extras {
  exportedAt: number | null; resin: { value: number; nextAt: number | null } | null;
  abyss: Progress | null; theater: Progress | null; welkinDays: number | null;
  realmCurrency: { value: number; limit: number } | null; transformerReadyAt: number | null;
  expeditions: { character: string; doneAt: number | null }[];
  savedTeams: { name: string; characters: string[] }[];
}
export type Action =
  | { code: "abyssStars"; missing: number; endsAt: number | null }
  | { code: "theaterStars"; missing: number }
  | { code: "buildCharacter"; character: string; noWeapon: boolean; artifacts: number };
export type RankedAction = Action & { priority: number; active: boolean };
export interface ImportView {
  source: string;
  summary: Record<string, number>;
  warnings: unknown[];
  audit: { characters: CharacterRow[]; issues: Issue[] };
  builds: Record<string, BuildView>;
  actions: RankedAction[];
  extras: Extras;
  names: Record<string, string>;
  data: { gameVersion: string; source: { name: string; commit: string; license: string } };
}

// gcsim (mirrors app/src-tauri/src/gcsim_cmd.rs and crates/miga-gcsim).
export interface GcsimStatus { installed: boolean; tag: string; size: number; cached: number; fetchedAt: number | null }
/** What blocks a build from being simulated exactly (crates/miga-gcsim, `Problem`). */
export type Problem =
  | { kind: "notOwned" | "characterUnknown"; character: string }
  | { kind: "weaponUnknown"; character: string; weapon: string }
  | { kind: "setUnknown"; character: string; set: string }
  | { kind: "action"; character: string; action: string }
  | { kind: "statUnknown"; character: string; stat: string };
/** Error of a gcsim command (app/src-tauri/src/gcsim_cmd.rs, `CmdError`). */
export type CmdError =
  | { code: "notInstalled" | "noRotations" | "noAccount" }
  | { code: "notSimulable"; problems: Problem[] }
  | { code: "gcsim" | "other"; message: string }
  | { code: "timeout"; seconds: number };
export interface SimStat { mean: number; sd: number; min: number; max: number }
/** What gcsim measured for a team: reactions per fight; share of damage amplified, by element; aura uptime (0–1). */
export interface Profile { reactions: Record<string, number>; amplified: Record<string, number>; elements: Record<string, number>; auras: Record<string, number> }
export interface SimView { result: { simVersion: string; iterations: number; duration: number; dps: SimStat; characterDps: Record<string, SimStat>; waits: Record<string, Record<string, number>>; profile: Profile } }
export interface Ranked { team: string[]; entryId: string; description: string; submitter: string; created: number; publishedDps: number; variants: number; dps: number; sd: number; characterDps: Record<string, number>; waits: Record<string, Record<string, number>>; iterations: number; profile: Profile }
export interface SavedAnalysis { fingerprint: string; created: number; iterations: number; current: boolean; analysis: { ranked: Ranked[]; failed: number; timedOut: number; simulated: number; unequipped: Record<string, number>; seconds: number } }
/** Final stats gcsim computed for one character (GOOD-style keys, % in percent points). */
export interface CharacterStats { stats: Record<string, number>; simVersion: string }

export const api = {
  importGood: (json: string, lang: Lang) => invoke<ImportView>("import_good", { json, lang }),
  saveAccount: (json: string) => invoke<void>("save_account", { json }),
  loadAccount: () => invoke<string | null>("load_account"),
  forgetAccount: () => invoke<void>("forget_account"),
  gcsimStatus: () => invoke<GcsimStatus>("gcsim_status"),
  gcsimInstall: () => invoke<void>("gcsim_install"),
  kqmSync: () => invoke<number>("kqm_sync"),
  gcsimAnalysis: () => invoke<SavedAnalysis | null>("gcsim_analysis"),
  gcsimAnalyze: () => invoke<SavedAnalysis>("gcsim_analyze"),
  gcsimSimulate: (entryId: string) => invoke<SimView>("gcsim_simulate", { entryId }),
  gcsimCharacterStats: (key: string) => invoke<CharacterStats>("gcsim_character_stats", { key }),
};
