import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Lang } from "./i18n";

export type Element = "anemo" | "geo" | "electro" | "dendro" | "hydro" | "pyro" | "cryo";
export type WeaponType = "sword" | "claymore" | "polearm" | "catalyst" | "bow";
export type Stats = Record<string, number>;

export interface CharacterSummary {
  key: string; name: string; title: string; element: Element | null; rarity: number;
  weaponType: WeaponType; region: string | null;
}
export interface Talent { key: string; name: string; lines: string[]; params: string[] }
export interface CharacterDetail extends CharacterSummary {
  description: string; constellationName: string; baseStats90: Stats; talents: Talent[];
}
export interface WeaponSummary {
  key: string; name: string; rarity: number; weaponType: WeaponType; stats: Stats; passiveName: string;
}
export interface WeaponDetail extends WeaponSummary {
  description: string; passiveByRefinement: string[]; maxLevel: number;
}
export interface SetSummary {
  key: string; name: string; rarities: number[]; effects: Record<string, string>; pieces: Record<string, string>;
}

// Account import (mirrors app/src-tauri/src/lib.rs and crates/miga-audit).
export interface WeaponRef { key: string; name: string; rarity: number | null; refinement: number }
export interface CharacterRow {
  key: string; name: string; known: boolean; element: Element | null; rarity: number | null;
  weaponType: WeaponType | null; constellation: number; weapon: WeaponRef | null;
  sets: [string, number][]; activeBonuses: [string, number][]; artifactCount: number;
  flags: ("noWeapon" | "noArtifacts" | "incompleteArtifacts")[];
}
export interface SpareWeapon {
  key: string; name: string; rarity: number | null; weaponType: WeaponType | null; bestRefinement: number; copies: number;
}
export interface Issue {
  code: "unknownCharacter" | "unknownWeapon" | "unknownArtifactSet" | "weaponTypeMismatch";
  [k: string]: unknown;
}
export interface FinalStats {
  baseHp: number; baseAtk: number; baseDef: number; totals: Stats; gaps: string[];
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
  | { code: "buildCharacter"; character: string; noWeapon: boolean; artifacts: number }
  | { code: "levelArtifacts"; character: string; count: number }
  | { code: "completeSet"; character: string; set: string; have: number; need: number }
  | { code: "unusedWeapons"; keys: string[] };
export type RankedAction = Action & { priority: number; active: boolean };
export interface BuildQuality { critValue: number; artifactCount: number; maxLevelCount: number }
export interface HitDamage {
  id: string; move: "normal" | "charged" | "plunging" | "skill" | "burst"; element: string;
  multipliers: [string, number][]; nonCrit: number; crit: number; average: number;
  conditional: boolean; partial: boolean; unverifiedMechanic: boolean; multi: number;
}
export interface Enemy { level: number; res: number; defReduction: number; defIgnore: number }
export interface ImportView {
  source: string;
  summary: Record<string, number>;
  warnings: unknown[];
  audit: { characters: CharacterRow[]; spareWeapons: SpareWeapon[]; issues: Issue[] };
  stats: Record<string, FinalStats>;
  quality: Record<string, BuildQuality>;
  damage: Record<string, HitDamage[]>;
  enemy: Enemy;
  unmodelled: Record<string, string[]>;
  actions: RankedAction[];
  extras: Extras;
  names: Record<string, string>;
  data: { gameVersion: string; source: { name: string; commit: string; license: string } };
}

export interface ReactionInput { charLevel: number; em: number; reactionBonus: number; enemyRes: number }
export interface ReactionView {
  key: string; family: "amplifying" | "additive" | "transformative" | "shield" | "lunar" | "stellar";
  elements: string[]; multiplier: number | null; ampVariants: [string, number][]; damageElement: string | null;
  crit: "never" | "onlyWithSpecificBuffs" | "usesCharacterCrit"; verified: boolean;
  result: { value: number | null; ampByTrigger: [string, number][]; emBonus: number; levelMultiplier: number };
}

export interface Assumptions { conditionsOn: boolean; maxStacks: boolean }
export interface CompareRow {
  key: string; name: string; rarity: number; refinement: number | null; owned: boolean; current: boolean;
  value: number; relative: number; unmodelled: string[]; conditional: boolean;
}

export type ReactionMode = "vaporize" | "melt" | "aggravate" | "spread";
export interface Received { from: string; stat: string; value: number }
export interface MemberResult {
  key: string; stats: FinalStats; hits: HitDamage[]; received: Received[]; reaction: ReactionMode | null;
}
export interface TeamView {
  members: MemberResult[]; resonances: string[]; resChange: Record<string, number>; resSources: Received[]; unmodelled: string[];
  assumptions: Assumptions; enemy: Enemy; solo: Record<string, Stats>; names: Record<string, string>;
}

export interface Localized { fr: string; en: string }
export interface Step { character: string; hit: string; count: number; limited?: boolean; factor?: number | null; from?: string | null; casts?: number | null; note?: Localized | null }
export interface Rotation {
  kind: "sourced" | "custom"; duration: number; steps: Step[];
  source?: { title: string; url: string | null; date: string | null; notation?: string[] } | null;
  notCounted?: Localized[];
}
export interface RotationView { rotation: Rotation | null; result: { total: number; dps: number; perCharacter: Record<string, number>; missing: Step[]; stepCounts: number[] } | null }
export interface TimelineView {
  duration: number; total: number; dps: number; perCharacter: Record<string, number>;
  placed: { character: string; token: string; at: number }[];
  hits: { character: string; hit: string; count: number; total: number }[];
  reactions: { reaction: string; count: number; damage: number }[];
  assumptions: Localized[]; assumed: string[]; gaugeNotes: string[]; unresolvedRules: string[]; missing: number;
}
export interface GcsimStatus { installed: boolean; tag: string; size: number; url: string; sha256: string; cached: number; fetchedAt: number | null }
export interface EntryView { id: string; description: string; submitter: string; created: number; publishedDps: number; targetCount: number }
export interface TeamOption { team: string[]; owned: boolean[]; variants: number; best: EntryView }
export interface SimStat { mean: number; sd: number; min: number; max: number }
export interface SimView { entry: EntryView; yours: string[]; publishedBuilds: string[]; result: { simVersion: string; iterations: number; duration: number; dps: SimStat; characterDps: Record<string, SimStat> }; problems: unknown[] }
export interface Ranked { team: string[]; entryId: string; description: string; submitter: string; created: number; publishedDps: number; variants: number; dps: number; sd: number; characterDps: Record<string, number>; waits: Record<string, Record<string, number>>; iterations: number }
export interface SavedAnalysis { fingerprint: string; created: number; iterations: number; current: boolean; analysis: { ranked: Ranked[]; failed: number; timedOut: number; simulated: number; unequipped: Record<string, number>; seconds: number } }
export interface SummonView { key: string; character: string; cast: string; name: Localized; hits: string[]; source: string }
export interface DpsRow {
  key: string; name: string; rarity: number; refinement: number | null; owned: boolean; current: boolean;
  teamDps: number; personalDps: number; relTeam: number; relPersonal: number; unmodelled: string[]; conditional: boolean;
}

export const api = {
  openUrl: (url: string) => openUrl(url),
  teamRotation: (team: string[], reactions: Record<string, ReactionMode>, assumptions: Assumptions, rotation: Rotation | null) =>
    invoke<RotationView>("team_rotation", { team, reactions, assumptions, rotation }),
  saveRotation: (team: string[], rotation: Rotation | null) => invoke<void>("save_rotation", { team, rotation }),
  timelineEval: (team: string[], notation: string, duration: number | null, gauge: boolean, assumptions: Assumptions) =>
    invoke<TimelineView>("timeline_eval", { team, notation, duration, gauge, assumptions }),
  gcsimStatus: () => invoke<GcsimStatus>("gcsim_status"),
  gcsimInstall: () => invoke<void>("gcsim_install"),
  kqmSync: () => invoke<number>("kqm_sync"),
  kqmTeams: (minOwned: number) => invoke<TeamOption[]>("kqm_teams", { minOwned }),
  gcsimAnalysis: () => invoke<SavedAnalysis | null>("gcsim_analysis"),
  gcsimAnalyze: () => invoke<SavedAnalysis>("gcsim_analyze"),
  gcsimSimulate: (entryId: string) => invoke<SimView>("gcsim_simulate", { entryId }),
  teamSummons: (team: string[]) => invoke<SummonView[]>("team_summons", { team }),
  compareDps: (character: string, kind: "weapons" | "sets", team: string[], reactions: Record<string, ReactionMode>, assumptions: Assumptions, rotation: Rotation, lang: Lang) =>
    invoke<DpsRow[]>("compare_dps", { character, kind, team, reactions, assumptions, rotation, lang }),
  saveCustom: (kind: "logo" | "cursor", dataUrl: string | null) => invoke<void>("save_custom", { kind, dataUrl }),
  loadCustom: () => invoke<Record<string, string>>("load_custom"),
  teamEval: (team: string[], reactions: Record<string, ReactionMode>, assumptions: Assumptions, lang: Lang) =>
    invoke<TeamView>("team_eval", { team, reactions, assumptions, lang }),
  compare: (character: string, kind: "weapons" | "sets", hits: string[], assumptions: Assumptions, lang: Lang,
    team: string[] | null = null, reactions: Record<string, ReactionMode> = {}) =>
    invoke<CompareRow[]>("compare", { character, kind, metric: { hits }, assumptions, team, reactions, lang }),
  saveAccount: (json: string) => invoke<void>("save_account", { json }),
  loadAccount: () => invoke<string | null>("load_account"),
  forgetAccount: () => invoke<void>("forget_account"),
  reactions: (input: ReactionInput) => invoke<ReactionView[]>("reactions", { input }),
  importGood: (json: string, lang: Lang) => invoke<ImportView>("import_good", { json, lang }),
  listCharacters: (lang: Lang) => invoke<CharacterSummary[]>("list_characters", { lang }),
  characterDetail: (key: string, lang: Lang) => invoke<CharacterDetail>("character_detail", { key, lang }),
  listWeapons: (lang: Lang) => invoke<WeaponSummary[]>("list_weapons", { lang }),
  weaponDetail: (key: string, lang: Lang) => invoke<WeaponDetail>("weapon_detail", { key, lang }),
  listSets: (lang: Lang) => invoke<SetSummary[]>("list_sets", { lang }),
};
