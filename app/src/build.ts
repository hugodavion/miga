// How one character's exported build is read and written, shared by the cards and the sheet.
import type { BuildView } from "./api";
import { tr, type Strings } from "./i18n";
import { num } from "./ui";

export const SLOTS = ["flower", "plume", "sands", "goblet", "circlet"] as const;

/** gcsim keys with no official in-game name: shown as gcsim names them. */
const GCSIM_ONLY: Record<string, string> = { atkSPD_: "atkspd%", dmg_: "dmg%" };

/** A stat value as exported or as gcsim gives it (percent stats in percent points). */
export const fmtValue = (key: string, v: number, lang: string) =>
  key.endsWith("_") ? `${v.toLocaleString(lang, { maximumFractionDigits: 1, minimumFractionDigits: 1 })} %` : num(v, lang);
export const statName = (t: Strings, key: string) => GCSIM_ONLY[key] ?? tr(t, `stat_${key}`);

/** Crit Value of one piece's substats: 2 × CRIT Rate + CRIT DMG. */
export function artifactCv(a: BuildView["artifacts"][number]): number {
  let cr = 0;
  let cd = 0;
  for (const [stat, val] of a.substats) {
    if (stat === "critRate_") cr += val;
    if (stat === "critDMG_") cd += val;
  }
  return 2 * cr + cd;
}

/** A character's total Crit Value, as Akasha counts it: the substats of every worn piece,
 *  plus the circlet's main stat when it is CRIT Rate (twice) or CRIT DMG (once). The weapon,
 *  the character and the sets are left out. A main stat the game table does not give adds nothing. */
export function totalCv(b: BuildView): number {
  let cv = b.artifacts.reduce((s, a) => s + artifactCv(a), 0);
  for (const a of b.artifacts) {
    if (a.slot !== "circlet" || a.mainValue == null) continue;
    if (a.mainStat === "critRate_") cv += 2 * a.mainValue;
    else if (a.mainStat === "critDMG_") cv += a.mainValue;
  }
  return cv;
}
export const fmtCv = (cv: number, lang: string) => cv.toLocaleString(lang, { maximumFractionDigits: 1 });

/** The active set bonuses as the backend worked them out from the game data's piece counts. */
export function activeSetsLabel(b: BuildView, name: (x: string) => string, noneLabel: string): string {
  const parts = b.activeSets.map((s) => `${s.pieces}p ${name(s.set)}`);
  return parts.length > 0 ? parts.join(" + ") : noneLabel;
}
