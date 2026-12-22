import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Lang } from "./i18n";

export interface WatchStatus {
  folder: string | null;
  lastFile: string | null;
  lastImportedAt: number | null;
}
export interface WatchImportPayload {
  fileName: string;
  json: string;
}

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
    /** The main stat's value from the game's table (percent points); null when the table has none. */
    mainValue: number | null;
    substats: [string, number][];
  }[];
  /** The set bonuses worn, from the game data's piece counts (biggest first). */
  activeSets: { set: string; pieces: number }[];
}
/** A repair the import made to the export (crates/miga-account, `ImportWarning`). */
export type ImportWarning =
  | { code: "newerFormatVersion"; version: number }
  | { code: "duplicateCharacter"; key: string }
  | { code: "outOfRange"; entity: string; key: string; field: string; value: number }
  | { code: "unknownSlot"; artifact_index: number; slot: string }
  | { code: "unknownStat"; artifact_index: number; stat: string }
  | { code: "unknownLocation"; entity: string; key: string; location: string }
  | { code: "ambiguousTraveler"; candidates: string[]; chosen: string }
  | { code: "extraWeaponEquipped"; character: string; weapon: string }
  | { code: "duplicateArtifactSlot"; character: string; slot: string };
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
  warnings: ImportWarning[];
  audit: { characters: CharacterRow[]; issues: Issue[] };
  builds: Record<string, BuildView>;
  /** What the pinned gcsim cannot simulate in this account. */
  gcsimGaps: Problem[];
  gcsimVersion: string;
  actions: RankedAction[];
  extras: Extras;
  names: Record<string, string>;
  data: { gameVersion: string; source: { name: string; commit: string; license: string } };
}

// gcsim (mirrors app/src-tauri/src/gcsim_cmd.rs and crates/miga-gcsim).
export interface GcsimStatus { installed: boolean; tag: string; pinnedTag: string; size: number; cached: number; fetchedAt: number | null; durationsKnown: boolean }
/** What blocks a build from being simulated exactly (crates/miga-gcsim, `Problem`). */
export type Problem =
  | { kind: "notOwned" | "characterUnknown"; character: string }
  | { kind: "noWeapon"; character: string }
  | { kind: "weaponUnknown"; character: string; weapon: string }
  | { kind: "setUnknown"; character: string; set: string }
  | { kind: "action"; character: string; action: string }
  | { kind: "statUnknown"; character: string; stat: string };
/** Why a team cannot be optimised from the owned gear (crates/miga-gcsim, `optimize::NotOptimizable`). */
export type NotOptimizable =
  | { kind: "noRequiredWeapon"; character: string; needle: string }
  | { kind: "notEnoughArtifacts"; character: string }
  | { kind: "noBuild"; character: string };
/** The build kept for one team after "Optimiser" (crates/miga-gcsim, `potential::PotentialBuild`). */
export interface PotentialBuild {
  entryId: string; team: string[]; dps: number; sd: number; iterations: number;
  members: { character: string; weapon: number; pieces: number[] }[];
  created: number; notOptimizable?: NotOptimizable | null;
  /** Each member's weapon and set bonuses, read from the export (gcsim_potential_builds only). */
  gear?: MemberGear[];
}
/** What an optimised member wears (crates/miga-gcsim, `potential::MemberGear`); `pieces` is the bonus's piece count from the game data (2 or 4 for most sets). */
export interface MemberGear { character: string; weapon: string; refinement: number; sets: { set: string; pieces: number }[] }
/** Progress of "Optimiser" on one team (event "gcsim-optimize-progress"). */
export interface OptimizeProgress { entryId: string; done: number; total: number; seconds: number }
/** Error of a gcsim command (app/src-tauri/src/gcsim_cmd.rs, `CmdError`). */
export type CmdError =
  | { code: "notInstalled" | "noRotations" | "noAccount" | "cancelled" | "updatesNotConfigured" | "notOptimized" }
  | { code: "notOptimizable"; reason: NotOptimizable }
  | { code: "notSimulable"; problems: Problem[] }
  | { code: "gcsim" | "other"; message: string }
  | { code: "timeout"; seconds: number }
  | { code: "incompatible"; tag: string; mismatches: string[] };
/** A gcsim release as GitHub publishes it (crates/miga-gcsim, `run::Release`). */
/** A newer M.I.G.A. offered by the signed release feed. */
export interface AppUpdate { version: string; current: string; date: string | null }
export interface GcsimRelease { tag: string; url: string; size: number; sha256: string }
export interface SimStat { mean: number; sd: number; min: number; max: number }
/** What gcsim measured for a team: reactions per fight; share of damage amplified, by element; aura uptime (0–1). */
export interface Profile { reactions: Record<string, number>; amplified: Record<string, number>; elements: Record<string, number>; auras: Record<string, number> }
export interface SimView { result: { simVersion: string; iterations: number; duration: number; dps: SimStat; characterDps: Record<string, SimStat>; waits: Record<string, Record<string, number>>; profile: Profile } }
/** One action gcsim executed in the sample fight (params as gcsim logged them, e.g. "hold=1"). */
export interface SampleAction { character: string; action: string; params: string[]; at: number }
/** One fight gcsim played with a rotation (`-sample`). */
export interface RotationSample { seed: string; simVersion: string; duration: number; actions: SampleAction[] }
export interface KqmAssumptions {
  constellations?: Record<string, number>;
  /** GOOD key → start_energy the author wrote; missing/empty = everyone starts full. */
  startEnergy?: Record<string, number>;
  targetLevel?: number | null;
  targetResist?: number | null;
  energyInterval?: string | null;
}
/** A composition measured but left out of the ranking, with the limits that were applied. */
export interface Excluded { team: string[]; entryId: string; targets: number; reason: "scriptStalled" | "missingConstellation" | "missingWeapon";
  /** Total over all targets; publishedDps is per target. */
  dps: number; publishedDps: number; iterations: number; missingConstellations: number; cooldownWait: number; limitPct: number; waitLimit: number;
  /** Filled for "missingWeapon": the weapon family the rotation waits on, per member (GOOD key). */
  missingWeapons?: { character: string; family: "favonius" | "sacrificial" }[] }
export interface Ranked { team: string[]; entryId: string; description: string; submitter: string; created: number; publishedDps: number; variants: number; dps: number; sd: number; characterDps: Record<string, number>; waits: Record<string, Record<string, number>>; iterations: number; profile: Profile;
  /** Targets of the fight: dps is the total over all of them, publishedDps is per target. */
  targets?: number;
  /** Published config assumptions (constellations, target lvl/resist, free energy). */
  assumptions?: KqmAssumptions;
  /** Potential only: dps was measured with the gear worn now (it beat the published build). */
  ownGear?: boolean;
  /** Potential only: what the gear worn now measured, whichever build won. */
  own?: OwnMeasure | null; }
/** gcsim's measure of a team with the gear the player wears now. */
export interface OwnMeasure { dps: number; sd: number; iterations: number }
/** Why an owned character can be in no ranking (crates/miga-gcsim, `analysis::Absence`). */
export type Absence = { kind: "unknownToGcsim" } | { kind: "noRotation" } | { kind: "missingTeammates"; missing: string[] };
/** The owned characters concerned (GOOD keys), and when the rotations were read (Unix seconds). */
export interface Absences { fetchedAt: number; characters: Record<string, Absence> }
export interface SavedAnalysis { fingerprint: string; created: number; iterations: number; current: boolean; /** The gcsim that measured it (can be older than the one in use). */ gcsimTag?: string | null; analysis: { ranked: Ranked[]; excluded?: Excluded[]; failed: number; timedOut: number; simulated: number; unequipped: Record<string, number>; seconds: number; reused?: number; ownedWeaponsOnly?: boolean } }
/** One owned weapon tried on a team member (crates/miga-gcsim, `optimize`). */
export interface WeaponTrial {
  weapon: string; refinement: number; level: number; current: boolean; heldBy: string | null;
  dps: number | null; sd: number | null; iterations: number; problems: Problem[];
  /** The same copy raised to level 90, measured apart (below 90 only). */
  at90?: { dps: number; sd: number; iterations: number } | null;
}
/** What gcsim measured on one side of a comparison (crates/miga-gcsim, `optimize::Why`). */
export interface Why { characterDps: Record<string, number>; waits: Record<string, Record<string, number>>; stats: Record<string, number> }
export interface MemberWeapons { character: string; trials: WeaponTrial[]; gain: number | null; before?: Why | null; after?: Why | null; }
/** One artifact change kept, measured on top of the ones before it. */
export interface ArtifactSwap {
  character: string; slot: "flower" | "plume" | "sands" | "goblet" | "circlet"; artifact: number;
  set: string; mainStat: string; level: number; rarity: number; substats: [string, number][]; heldBy: string | null;
  dps: number; sd: number; baseDps: number; baseSd: number; iterations: number; before?: Why | null; after?: Why | null;
}
export interface ArtifactAdvice {
  tried: number; swaps: ArtifactSwap[];
  combined: { baseDps: number; baseSd: number; dps: number; sd: number; iterations: number } | null;
}
/** One member wearing four pieces of one set, or 2 + 2 of two sets (crates/miga-gcsim, `optimize::sets`). */
export interface SetPiece { slot: "flower" | "plume" | "sands" | "goblet" | "circlet"; artifact: number; set?: string; mainStat: string; level: number; current: boolean; heldBy: string | null; substats?: [string, number][] }
export interface SetTrial { set: string; second?: string | null; pieces: SetPiece[]; dps: number; sd: number; baseDps: number; baseSd: number; iterations: number; before?: Why | null; after?: Why | null; }
export interface SetAdvice { measured: number; members: { character: string; sets: SetTrial[] }[] }
/** Hypothetical 4-piece set bonus tested at equal stats (farming guide). */
export interface FarmSet { set: string; dps: number; sd: number; baseDps: number; baseSd: number; iterations: number; ownedSlots: number }
export interface FarmAdvice { measured: number; members: { character: string; sets: FarmSet[] }[] }
/** One full coupled build (weapon + sets + 5 artifacts) measured by gcsim (`optimize::solver`). */
export interface SolvedBuild {
  weapon: number; weaponKey: string; refinement: number; weaponLevel: number;
  weaponSimulatedAt90?: boolean;
  weaponCurrent: boolean; weaponHeldBy: string | null;
  sets: string[]; pieces: SetPiece[];
  dps: number; sd: number; baseDps: number; baseSd: number; iterations: number;
  before?: Why | null; after?: Why | null;
}
export interface MemberSolved { character: string; erTarget: number; baseEr: number; baseEnergyWait: number; erFloorApplied?: number | null; builds: SolvedBuild[] }
export interface CombinedTeam { baseDps: number; baseSd: number; dps: number; sd: number; iterations: number; changed: string[] }
export interface SolverAdvice { measured: number; members: MemberSolved[]; combined?: CombinedTeam | null }
export interface AbyssPairAdvice {
  measured: number; entryA: string; entryB: string;
  teamA: SolverAdvice; teamB: SolverAdvice;
  baseMinDps: number; newMinDps: number; baseTotalDps: number; newTotalDps: number;
}
/** One step of a member measured alone (talent, level, weapon level). */
export interface StepGain {
  character: string; step: "attack" | "skill" | "burst" | "level90" | "weaponLevel90"; from: number; to: number;
  dps: number; sd: number; baseDps: number; baseSd: number; iterations: number;
  before?: Why | null; after?: Why | null;
}
/** Final stats gcsim computed for one character (GOOD-style keys, % in percent points). */
export interface CharacterStats { stats: Record<string, number>; simVersion: string }

/** Versions of everything the app relies on (app/src-tauri/src/lib.rs, `About`). */
export interface CustomRotation { id: string; description: string; team: string[]; targetCount: number; simDuration: number }
/** Versions of everything the app relies on (app/src-tauri/src/lib.rs, `About`). */
export interface CacheInfo { bytes: number; files: number }
/** The system and the end of the error log, for the copied diagnostics. */
export interface DiagnosticExtra { os: string; arch: string; log: string[] }
export interface AboutInfo {
  app: string; gcsimTag: string; gcsimCommit: string;
  data: { gameVersion: string; source: { name: string; commit: string; license: string } };
}

export const api = {
  importGood: (json: string, lang: Lang) => invoke<ImportView>("import_good", { json, lang }),
  about: () => invoke<AboutInfo>("about"),
  iconCatalog: () => invoke<Record<string, string>>("icon_catalog"),
  openLogFolder: () => invoke<void>("open_log_folder"),
  diagnosticExtra: () => invoke<DiagnosticExtra>("diagnostic_extra"),
  logUiError: (detail: string) => invoke<void>("log_ui_error", { detail }),
  saveAccount: (json: string) => invoke<void>("save_account", { json }),
  loadAccount: () => invoke<string | null>("load_account"),
  forgetAccount: () => invoke<void>("forget_account"),
  gcsimStatus: () => invoke<GcsimStatus>("gcsim_status"),
  gcsimInstall: () => invoke<void>("gcsim_install"),
  gcsimLatest: () => invoke<GcsimRelease>("gcsim_latest"),
  gcsimUpdate: () => invoke<string>("gcsim_update"),
  gcsimUsePinned: () => invoke<void>("gcsim_use_pinned"),
  appUpdateCheck: () => invoke<AppUpdate | null>("app_update_check"),
  appUpdateInstall: () => invoke<void>("app_update_install"),
  kqmSync: () => invoke<number>("kqm_sync"),
  customRotationsList: () => invoke<CustomRotation[]>("custom_rotations_list"),
  customRotationAdd: (description: string, config: string) => invoke<CustomRotation>("custom_rotation_add", { description, config }),
  customRotationRemove: (id: string) => invoke<void>("custom_rotation_remove", { id }),
  gcsimAbsences: () => invoke<Absences | null>("gcsim_absences"),
  gcsimAnalysis: (potential = false, ownedWeaponsOnly = false) => invoke<SavedAnalysis | null>("gcsim_analysis", { potential, ownedWeaponsOnly }),
  gcsimAnalyze: (potential = false, ownedWeaponsOnly = false) => invoke<SavedAnalysis>("gcsim_analyze", { potential, ownedWeaponsOnly }),
  gcsimOptimize: (entryIds: string[]) => invoke<PotentialBuild[]>("gcsim_optimize", { entryIds }),
  gcsimPotentialBuilds: () => invoke<Record<string, PotentialBuild>>("gcsim_potential_builds"),
  /** `kind`: "analysis" | "advice" | "potential" | "rotation"; none stops every calculation. */
  gcsimCancel: (kind?: "analysis" | "advice" | "potential" | "rotation") => invoke<void>("gcsim_cancel", { kind }),
  gcsimCacheInfo: () => invoke<CacheInfo>("gcsim_cache_info"),
  gcsimCacheClear: () => invoke<CacheInfo>("gcsim_cache_clear"),
  gcsimConfig: (entryId: string, potential = false) => invoke<string>("gcsim_config", { entryId, potential }),
  gcsimRotationSample: (entryId: string, potential: boolean, author: boolean, run: boolean) => invoke<RotationSample | null>("gcsim_rotation_sample", { entryId, potential, author, run }),
  gcsimView: (entryId: string, potential = false) => invoke<void>("gcsim_view", { entryId, potential }),
  kqmOpen: (entryId: string) => invoke<void>("kqm_open", { entryId }),
  openTeyvatMe: () => invoke<void>("open_teyvat_me"),
  gcsimCharacterConfig: (key: string) => invoke<string>("gcsim_character_config", { key }),
  gcsimPotentialBuild: (entryId: string, key: string) => invoke<BuildView | null>("gcsim_potential_build", { entryId, key }),
  gcsimWeapons: (entryId: string, potential = false, onlyCharacter?: string) => invoke<MemberWeapons[]>("gcsim_weapons", { entryId, potential, onlyCharacter }),
  gcsimArtifacts: (entryId: string, potential = false, onlyCharacter?: string) => invoke<ArtifactAdvice>("gcsim_artifacts", { entryId, potential, onlyCharacter }),
  gcsimSets: (entryId: string, potential = false, onlyCharacter?: string) => invoke<SetAdvice>("gcsim_sets", { entryId, potential, onlyCharacter }),
  gcsimFarmSets: (entryId: string, potential = false, onlyCharacter?: string) => invoke<FarmAdvice>("gcsim_farm_sets", { entryId, potential, onlyCharacter }),
  gcsimSolve: (entryId: string, potential = false, weaponLvl90?: boolean, onlyCharacter?: string, erFloors?: Record<string, number>) => invoke<SolverAdvice>("gcsim_solve", { entryId, potential, weaponLvl90, onlyCharacter, erFloors }),
  gcsimSolvePair: (entryA: string, entryB: string, potential = false) => invoke<AbyssPairAdvice>("gcsim_solve_pair", { entryA, entryB, potential }),
  gcsimProgression: (entryId: string, potential = false, onlyCharacter?: string) => invoke<StepGain[]>("gcsim_progression", { entryId, potential, onlyCharacter }),
  gcsimSavedAdvice: (kind: string, entryId: string, potential = false, weaponLvl90?: boolean, onlyCharacter?: string, erFloors?: Record<string, number>) => invoke<{ created: number; fingerprint: string; result: unknown } | null>("gcsim_saved_advice", { kind, entryId, potential, weaponLvl90, onlyCharacter, erFloors }),
  gcsimSimulate: (entryId: string, potential = false) => invoke<SimView>("gcsim_simulate", { entryId, potential }),
  gcsimCharacterStats: (key: string) => invoke<CharacterStats>("gcsim_character_stats", { key }),
  watchFolderGet: () => invoke<WatchStatus>("watch_folder_get"),
  watchFolderPick: () => invoke<WatchStatus>("watch_folder_pick"),
  watchFolderScanNow: () => invoke<WatchImportPayload | null>("watch_folder_scan_now"),
  watchFolderClear: () => invoke<void>("watch_folder_clear"),
  onWatchImport: (cb: (payload: WatchImportPayload) => void) =>
    listen<WatchImportPayload>("watch-import", (e) => cb(e.payload)).catch(() => () => {}),
  onKqmSyncProgress: (cb: (fetched: number) => void) =>
    listen<number>("kqm-sync-progress", (e) => cb(e.payload)).catch(() => () => {}),
};
