import { invoke } from "@tauri-apps/api/core";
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
export interface ImportView {
  source: string;
  summary: Record<string, number>;
  warnings: unknown[];
  audit: { characters: CharacterRow[]; spareWeapons: SpareWeapon[]; issues: Issue[] };
  stats: Record<string, FinalStats>;
  data: { gameVersion: string; source: { name: string; commit: string; license: string } };
}

export interface ReactionInput { charLevel: number; em: number; reactionBonus: number; enemyRes: number }
export interface ReactionView {
  key: string; family: "amplifying" | "additive" | "transformative" | "shield" | "lunar" | "stellar";
  elements: string[]; multiplier: number | null; ampVariants: [string, number][]; damageElement: string | null;
  crit: "never" | "onlyWithSpecificBuffs" | "usesCharacterCrit"; verified: boolean;
  result: { value: number | null; ampByTrigger: [string, number][]; emBonus: number; levelMultiplier: number };
}

export const api = {
  reactions: (input: ReactionInput) => invoke<ReactionView[]>("reactions", { input }),
  importGood: (json: string, lang: Lang) => invoke<ImportView>("import_good", { json, lang }),
  listCharacters: (lang: Lang) => invoke<CharacterSummary[]>("list_characters", { lang }),
  characterDetail: (key: string, lang: Lang) => invoke<CharacterDetail>("character_detail", { key, lang }),
  listWeapons: (lang: Lang) => invoke<WeaponSummary[]>("list_weapons", { lang }),
  weaponDetail: (key: string, lang: Lang) => invoke<WeaponDetail>("weapon_detail", { key, lang }),
  listSets: (lang: Lang) => invoke<SetSummary[]>("list_sets", { lang }),
};
