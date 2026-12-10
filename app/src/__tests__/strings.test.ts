import { describe, expect, it } from "vitest";
import { strings } from "../i18n";
import { GCSIM_REACTIONS, TERM } from "../names";

type Dict = Record<string, string>;
const fr = strings.fr as unknown as Dict;
const en = strings.en as unknown as Dict;

/** GOOD stat keys of artifacts and of gcsim's final stats shown on the sheet. */
const STATS = [
  "hp", "hp_", "atk", "atk_", "def", "def_", "eleMas", "enerRech_", "critRate_", "critDMG_", "heal_",
  "physical_dmg_", "anemo_dmg_", "geo_dmg_", "electro_dmg_", "dendro_dmg_", "hydro_dmg_", "pyro_dmg_", "cryo_dmg_",
];
/** Keys the pages build at run time from a prefix. */
const DYNAMIC: Record<string, string[]> = {
  stat_: STATS,
  ele_: ["anemo", "geo", "electro", "dendro", "hydro", "pyro", "cryo"],
  res_: ["anemo", "geo", "electro", "dendro", "hydro", "pyro", "cryo"],
  resd_: ["anemo", "geo", "electro", "dendro", "hydro", "pyro", "cryo"],
  wt_: ["sword", "claymore", "polearm", "catalyst", "bow"],
  slot_: ["flower", "plume", "sands", "goblet", "circlet"],
  issue_: ["unknownCharacter", "unknownWeapon", "unknownArtifactSet", "weaponTypeMismatch"],
  nav_: ["home", "gcsim", "roster"],
  pg_: ["attack", "skill", "burst", "level90", "weaponLevel90"],
  why_wait_: ["insufficient_energy", "skill_cd", "burst_cd", "swap_cd", "dash_cd", "insufficient_stamina"],
};

describe("strings", () => {
  it("French and English have the same keys", () => {
    expect(Object.keys(fr).sort()).toEqual(Object.keys(en).sort());
  });
  it("no string is empty", () => {
    for (const [k, v] of [...Object.entries(fr), ...Object.entries(en)]) expect(v, k).not.toBe("");
  });
  it("every key built at run time exists in both languages", () => {
    for (const [prefix, list] of Object.entries(DYNAMIC)) {
      for (const k of list) {
        expect(fr[prefix + k], `fr ${prefix}${k}`).toBeTruthy();
        expect(en[prefix + k], `en ${prefix}${k}`).toBeTruthy();
      }
    }
  });
  it("every reaction gcsim counts has an official name in both languages", () => {
    for (const r of GCSIM_REACTIONS) {
      const key = `rx_${TERM[r] ?? r}`;
      expect(fr[key], `fr ${key} (${r})`).toBeTruthy();
      expect(en[key], `en ${key} (${r})`).toBeTruthy();
    }
  });
  it("placeholders match between languages", () => {
    const holes = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
    for (const k of Object.keys(fr)) expect(holes(en[k] ?? ""), k).toEqual(holes(fr[k]));
  });
});

describe("elemental resonances", () => {
  it("use the game's own names and keep its conditions", () => {
    expect(fr.res_cryo).toBe("Gel pulvérisateur");
    expect(en.res_cryo).toBe("Shattering Ice");
    // The CRIT bonus is conditional: the official sentence says on which enemies.
    expect(fr.resd_cryo).toContain("gelés ou affectés par l'élément Cryo");
  });
});

describe("French wording", () => {
  it("speaks of the main DPS, not of a carry", () => {
    expect(fr.gc_onePerCarry).not.toMatch(/carry/i);
    expect(fr.ro_carryTag).not.toMatch(/carry/i);
  });
  it("names a missing weapon type without a gender guess", () => {
    expect(fr.hm_unlockMissingWeapon).not.toContain("(e)");
  });
});
