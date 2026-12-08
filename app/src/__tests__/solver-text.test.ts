// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import solverSource from "../../../crates/miga-gcsim/src/optimize/solver.rs?raw";
import { SOLVER_ER_WAIT_S } from "../pages/gcsim/AdviceTabs";
import { strings } from "../i18n";

type Dict = Record<string, string>;
const dicts = [strings.fr as unknown as Dict, strings.en as unknown as Dict];

describe("optimizer texts", () => {
  it("shows the same energy-wait limit as the optimizer uses", () => {
    const rust = solverSource.match(/const ER_WAIT_THRESHOLD: f64 = ([0-9.]+);/);
    expect(Number(rust?.[1])).toBe(SOLVER_ER_WAIT_S);
  });

  it("writes that limit wherever energy is judged", () => {
    for (const d of dicts) {
      for (const key of ["sv_text", "sv_erFloorsHint", "sv_erOk"]) expect(d[key], key).toContain("{s}");
    }
  });

  it("never calls a searched build optimal or credits gcsim with our limit", () => {
    for (const d of dicts) {
      expect(d.sv_actionKeep).toBeUndefined();
      expect(d.sv_erFloorsHint).not.toMatch(/seuil gcsim|gcsim threshold/i);
      expect(d.sv_rainbow).not.toMatch(/meilleures|best/i);
      expect(d.gc_heroPotential).not.toMatch(/potentiel maximal|full potential|meilleurs sets|best owned/i);
      expect(d.ro_potBuildNote).not.toMatch(/meilleur set|best owned/i);
    }
  });
});
