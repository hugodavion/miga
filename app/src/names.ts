import type { Strings } from "./i18n";

/** Every reaction name gcsim counts (gcsim v2.50.0, `source_reactions`, with the
 *  variants by element merged as miga-gcsim reads them). */
export const GCSIM_REACTIONS = [
  "aggravate", "bloom", "burgeon", "burning", "crystallize", "electrocharged", "freeze", "freeze-extend",
  "hyperbloom", "lunarbloom", "lunarcharged", "lunarcrystallize", "melt", "overload", "quicken", "shatter",
  "spread", "stellar-conduct", "stellar-swirl", "superconduct", "swirl", "vaporize",
] as const;

/** gcsim reaction or aura name → key of its official name in gamedata/manual/terms.json. */
export const TERM: Record<string, string> = {
  overload: "overloaded", shatter: "shattered", "stellar-conduct": "stellarconduct", "stellar-swirl": "stellarswirl",
  frozen: "freeze", "freeze-extend": "freeze",
};

const lookup = (t: Strings, key: string) => (t as unknown as Record<string, string | undefined>)[key];

/** Official name of a gcsim reaction, else gcsim's own name. */
export const reactionName = (t: Strings, r: string) => lookup(t, `rx_${TERM[r] ?? r}`) ?? r;
export const elementName = (t: Strings, e: string) => lookup(t, `ele_${e}`) ?? (e === "physical" ? t.gc_physical : e);
/** Auras are elements, or reaction states (frozen, quicken…). */
export const auraName = (t: Strings, a: string) => lookup(t, `ele_${a}`) ?? reactionName(t, a);
