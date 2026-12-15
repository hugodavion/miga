import { describe, expect, it } from "vitest";
import type { BuildView } from "../api";
import { activeSetsLabel, artifactCv, totalCv } from "../build";

type Piece = BuildView["artifacts"][number];
const piece = (slot: Piece["slot"], substats: [string, number][], mainStat = "hp", mainValue: number | null = 4780): Piece =>
  ({ set: "S", slot, level: 20, rarity: 5, mainStat, mainValue, substats });
const build = (artifacts: Piece[]): BuildView => ({
  level: 90, ascension: 6, constellation: 0, talents: { auto: 9, skill: 9, burst: 9 }, weapon: null, artifacts, activeSets: [],
});

describe("set bonuses", () => {
  const name = (k: string) => k;
  it("writes the bonuses the backend sends, from the game data, and none when there is none", () => {
    const b = { ...build([]), activeSets: [{ set: "A", pieces: 4 }, { set: "B", pieces: 2 }, { set: "C", pieces: 1 }] };
    expect(activeSetsLabel(b, name, "aucun")).toBe("4p A + 2p B + 1p C");
    expect(activeSetsLabel(build([]), name, "aucun")).toBe("aucun");
  });
});

describe("Crit Value", () => {
  it("a piece is 2 x CRIT Rate + CRIT DMG of its substats (an Akasha artifact: 54.45)", () => {
    const a = piece("sands", [["critDMG_", 7.77], ["critRate_", 23.34], ["eleMas", 16.32]], "atk_", 46.6);
    expect(artifactCv(a)).toBeCloseTo(54.45, 2);
  });

  it("the total adds the circlet's CRIT main stat (CRIT DMG counts once, CRIT Rate twice)", () => {
    const sub: [string, number][] = [["critRate_", 10], ["critDMG_", 20]];
    expect(totalCv(build([piece("flower", sub), piece("circlet", sub, "critDMG_", 62.2)]))).toBeCloseTo(40 + 40 + 62.2, 6);
    expect(totalCv(build([piece("circlet", sub, "critRate_", 31.1)]))).toBeCloseTo(40 + 62.2, 6);
  });

  it("a circlet with another main stat, or one the table does not know, adds nothing", () => {
    const sub: [string, number][] = [["critDMG_", 10]];
    expect(totalCv(build([piece("circlet", sub, "atk_", 46.6)]))).toBe(10);
    expect(totalCv(build([piece("circlet", sub, "critDMG_", null)]))).toBe(10);
  });

  it("only the circlet's main stat counts, whatever the other pieces' main stats are", () => {
    expect(totalCv(build([piece("goblet", [], "critDMG_", 62.2)]))).toBe(0);
  });
});
