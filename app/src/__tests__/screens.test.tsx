// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ImportView, Ranked, SavedAnalysis } from "../api";
import { strings } from "../i18n";

// The pages talk to the app's backend through `api` and listen to its events:
// both are replaced by a synthetic account and analysis.
const ranked = (id: string, team: string[], dps: number): Ranked => ({
  team, entryId: id, description: "Test rotation", submitter: "tester", created: 0, publishedDps: dps * 1.1,
  variants: 1, dps, sd: 1000, characterDps: Object.fromEntries(team.map((k) => [k, dps / team.length])),
  waits: { Bennett: { insufficient_energy: 2.5 } }, iterations: 1000,
  profile: { reactions: { vaporize: 40 }, amplified: { vaporize: 0.5 }, elements: { pyro: 0.8, hydro: 0.2 }, auras: { hydro: 0.6 } },
  targets: 1,
});
const saved: SavedAnalysis = {
  fingerprint: "test", created: 0, iterations: 30, current: true,
  analysis: {
    ranked: [ranked("t1", ["Bennett", "Xiangling"], 50000), ranked("t2", ["Kaeya", "Amber"], 20000)],
    failed: 0, timedOut: 0, simulated: 2, unequipped: { Amber: 3 }, seconds: 1,
  },
};
const view: ImportView = {
  source: "synthetic",
  summary: { characters: 4, weapons: 4, artifacts: 0 },
  warnings: [{ code: "duplicateCharacter", key: "Amber" }],
  audit: {
    characters: ["Bennett", "Xiangling", "Kaeya", "Amber"].map((k) => ({
      key: k, name: k, known: true, element: k === "Kaeya" ? "cryo" : "pyro", rarity: 4, weaponType: "sword",
      constellation: 6, weapon: k === "Amber" ? null : { key: "DullBlade", name: "Épée émoussée", rarity: 1, refinement: 1 },
      artifactCount: 0,
    })),
    issues: [],
  },
  builds: {
    Bennett: { level: 90, ascension: 6, constellation: 6, talents: { auto: 1, skill: 8, burst: 9 },
      weapon: { key: "DullBlade", level: 90, ascension: 6, refinement: 1 }, artifacts: [] },
  },
  gcsimGaps: [{ kind: "characterUnknown", character: "Kaeya" }],
  gcsimVersion: "v2.50.0",
  actions: [{ code: "abyssStars", missing: 4, endsAt: null, priority: 0, active: false }],
  extras: {
    exportedAt: 1, resin: { value: 120, nextAt: null }, abyss: { stars: 32, maxStars: 36, start: null, end: null },
    theater: null, welkinDays: 12, realmCurrency: null, transformerReadyAt: null, expeditions: [],
    savedTeams: [{ name: "Vape", characters: ["Bennett", "Xiangling"] }],
  },
  names: { Bennett: "Bennett", Xiangling: "Xiangling", Kaeya: "Kaeya", Amber: "Amber", DullBlade: "Épée émoussée" },
  data: { gameVersion: "7.2", source: { name: "Genshin Optimizer", commit: "abcdef0123", license: "MIT" } },
};

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../api", () => ({
  api: {
    gcsimAnalysis: () => Promise.resolve(saved),
    gcsimStatus: () => Promise.resolve({ installed: true, tag: "v2.50.0", size: 1, cached: 10, fetchedAt: 0, durationsKnown: true }),
    gcsimCharacterStats: () => Promise.resolve({ stats: { hp: 20000, atk: 1500, critRate_: 60 }, simVersion: "v2.50.0" }),
  },
}));

const { Home } = await import("../pages/Home");
const { Gcsim } = await import("../pages/Gcsim");
const { Roster } = await import("../pages/Roster");
const t = strings.fr;
const nav = { go: () => {}, openCharacter: () => {}, openTeams: () => {} };

afterEach(cleanup);

describe("screens", () => {
  it("home: account status, best team, import repairs and gcsim gaps", async () => {
    render(<Home t={t} lang="fr" view={view} busy={false} error={null} onFile={() => {}} onForget={() => {}} nav={nav} />);
    expect(await screen.findByText(t.hm_bestTitle)).toBeTruthy();
    expect(screen.getByText("32/36")).toBeTruthy();
    expect(screen.getAllByText(/50 000/).length).toBeGreaterThan(0);
    expect(screen.getByText(/gcsim ne connaît pas encore Kaeya/)).toBeTruthy();
    expect(screen.getByText(/Amber apparaît deux fois/)).toBeTruthy();
  });

  it("my teams: ranking, measurements and what slows the team down", async () => {
    render(<Gcsim t={t} lang="fr" view={view} />);
    expect(await screen.findByText(t.gc_measuresTitle)).toBeTruthy();
    expect(screen.getAllByText("Évaporation").length).toBeGreaterThan(0);
    expect(screen.getByText(/Bennett attend son énergie 2.5 s/)).toBeTruthy();
    expect(screen.getByText(t.wp_run)).toBeTruthy();
  });

  it("my characters: export as is, and gcsim's final stats", async () => {
    render(<Roster t={t} lang="fr" view={view} selected="Bennett" setSelected={() => {}} nav={nav} />);
    expect(await screen.findByText(t.ro_gcsimStats)).toBeTruthy();
    expect(await screen.findByText("20 000")).toBeTruthy();
    expect(screen.getByText("1 / 8 / 9")).toBeTruthy();
    expect(screen.getAllByText(t.ro_gap).length).toBe(1);
  });
});
