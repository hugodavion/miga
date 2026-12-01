import type { Ranked } from "./api";

/** One character in game, whatever the Traveler's element (GOOD keys differ). */
const person = (k: string) => (k.startsWith("Traveler") ? "Traveler" : k);

export interface Pair { a: Ranked; b: Ranked; weaker: number }

/** Pairs of ranked single-target teams with no character in common (the two halves
 *  of a Spiral Abyss chamber), best weaker half first. Pure sorting of gcsim's
 *  measurements: nothing is estimated. */
export function abyssPairs(ranked: Ranked[], limit: number): Pair[] {
  const teams = ranked.filter((r) => (r.targets ?? 1) === 1);
  const sets = teams.map((r) => new Set(r.team.map(person)));
  const out: Pair[] = [];
  for (let i = 0; i < teams.length; i++) {
    for (let j = i + 1; j < teams.length; j++) {
      if ([...sets[i]].some((k) => sets[j].has(k))) continue;
      out.push({ a: teams[i], b: teams[j], weaker: Math.min(teams[i].dps, teams[j].dps) });
    }
  }
  return out.sort((x, y) => y.weaker - x.weaker).slice(0, limit);
}
