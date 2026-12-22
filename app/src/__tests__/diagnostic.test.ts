import { describe, expect, it } from "vitest";
import { buildDiagnostic } from "../diagnostic";
import type { AboutInfo, GcsimStatus, SavedAnalysis } from "../api";

const info: AboutInfo = {
  app: "0.1.11", gcsimTag: "v2.50.0", gcsimCommit: "b107b5dc5cb88977bed5270e5d83e64934730d4d",
  data: { gameVersion: "6.2", source: { name: "Genshin Optimizer", commit: "abcdef0123", license: "MIT" } },
};
const status: GcsimStatus = { installed: true, tag: "v2.50.0", pinnedTag: "v2.50.0", size: 1, cached: 6025, fetchedAt: Date.UTC(2026, 11, 3) / 1000, durationsKnown: true };
const saved = (current: boolean): SavedAnalysis => ({
  fingerprint: "f", created: Date.UTC(2026, 11, 21) / 1000, iterations: 1000, current,
  analysis: { ranked: new Array(104).fill({}), excluded: [{} as never, {} as never], failed: 1, timedOut: 0, simulated: 0, unequipped: {}, seconds: 61.4 },
});
const base = { info, status, cache: { bytes: 5 * 1048576, files: 12 }, extra: { os: "windows", arch: "x86_64", log: [] as string[] }, lang: "fr", current: saved(true), potential: saved(false), potentialOwned: null };

describe("diagnostics for a bug report", () => {
  it("states versions, system, rotations date and each saved ranking", () => {
    const t = buildDiagnostic(base);
    expect(t).toContain("M.I.G.A. 0.1.11 (windows x86_64), language fr");
    expect(t).toContain("gcsim: v2.50.0 (installed, shipped version)");
    expect(t).toContain("KQM rotations: 6025, fetched 2026-12-03");
    expect(t).toContain("Current ranking: 104 teams, 1000 fights, saved 2026-12-21, up to date, 61 s, 2 excluded, 1 refused, 0 too long");
    expect(t).toContain("Potential ranking: 104 teams, 1000 fights, saved 2026-12-21, out of date");
    expect(t).toContain("Potential ranking (owned weapons): none saved");
    expect(t).toContain("Error log: empty");
  });

  it("says when another gcsim than the shipped one is in use, and lists the log's end", () => {
    const t = buildDiagnostic({ ...base, status: { ...status, tag: "v2.52.1" }, extra: { os: "windows", arch: "x86_64", log: ["1 gcsim: failed"] } });
    expect(t).toContain("gcsim: v2.52.1 (installed, adopted; shipped v2.50.0)");
    expect(t).toContain("Error log (last lines):\n  1 gcsim: failed");
  });

  it("still gives the versions when the system part and the rankings are unavailable", () => {
    const t = buildDiagnostic({ ...base, extra: null, current: null, potential: null });
    expect(t).toContain("M.I.G.A. 0.1.11, language fr");
    expect(t).toContain("Current ranking: none saved");
    expect(t).not.toContain("Error log");
  });

  it("carries nothing from the account", () => {
    const t = buildDiagnostic(base);
    expect(t).not.toMatch(/uid|nickname|email/i);
  });
});
