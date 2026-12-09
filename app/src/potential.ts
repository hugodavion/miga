// Potential mode: how the ranking is grouped by main DPS and how long "Optimiser"
// has left. Pure functions over what gcsim measured: nothing here scores anything.
import type { PotentialBuild, Ranked } from "./api";

/** Teams kept per main DPS. */
export const PER_CARRY = 3;

/** The main DPS of a team: the member with the most damage in gcsim's measurement
 *  (the same rule as crates/miga-gcsim `potential::carry_of`). */
export const carryOf = (r: Ranked): string | undefined =>
  Object.entries(r.characterDps).sort((a, b) => b[1] - a[1])[0]?.[0];

export interface CarryGroup { carry: string; teams: Ranked[] }

/** The `perCarry` best teams of each main DPS among those fought on `targets`
 *  targets, best first; groups come in the order of their best team. */
export function groupByCarry(ranked: Ranked[], targets: number, perCarry = PER_CARRY): CarryGroup[] {
  const groups: CarryGroup[] = [];
  for (const r of ranked) {
    if ((r.targets ?? 1) !== targets) continue;
    const carry = carryOf(r) ?? r.team[0] ?? r.entryId;
    const g = groups.find((x) => x.carry === carry);
    if (g) g.teams.push(r); else groups.push({ carry, teams: [r] });
  }
  for (const g of groups) {
    g.teams.sort((a, b) => b.dps - a.dps);
    g.teams.length = Math.min(g.teams.length, perCarry);
  }
  return groups;
}

/** Whether a team was optimised (it holds a build, or the reason it cannot be). */
export const isOptimised = (builds: Record<string, PotentialBuild>, entryId: string): boolean => !!builds[entryId];

/** Seconds left for `remaining` teams, from the time the finished ones took;
 *  `null` until one team is finished. */
export function optimizeEta(finishedSeconds: number[], remaining: number): number | null {
  if (finishedSeconds.length === 0 || remaining <= 0) return null;
  const mean = finishedSeconds.reduce((a, b) => a + b, 0) / finishedSeconds.length;
  return Math.round(mean * remaining);
}
