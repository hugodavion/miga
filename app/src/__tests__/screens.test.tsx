// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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
      weapon: { key: "DullBlade", level: 90, ascension: 6, refinement: 1 }, artifacts: [], activeSets: [] },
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

// Changed by a test to see the app without an analysis.
const mock = vi.hoisted(() => ({ saved: null as unknown }));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../api", () => ({
  api: {
    gcsimAbsences: () => Promise.resolve(null),
    gcsimAnalysis: () => Promise.resolve(mock.saved),
    gcsimStatus: () => Promise.resolve({ installed: true, tag: "v2.50.0", pinnedTag: "v2.50.0", size: 1, cached: 10, fetchedAt: 0, durationsKnown: true }),
    about: () => Promise.resolve({ app: "0.1.0", gcsimTag: "v2.50.0", gcsimCommit: "b107b5dc", data: view.data }),
    gcsimLatest: () => Promise.resolve({ tag: "v2.51.0", url: "", size: 37748736, sha256: "ab".repeat(32) }),
    gcsimSavedAdvice: () => Promise.resolve(null),
    gcsimWeapons: () => Promise.resolve([{ character: "Bennett", gain: null, trials: [{ weapon: "DullBlade", refinement: 1, level: 90, current: true, heldBy: null, dps: 50000, sd: 1000, iterations: 1000, problems: [] }] }]),
    gcsimCharacterStats: () => Promise.resolve({ stats: { hp: 20000, atk: 1500, critRate_: 60 }, simVersion: "v2.50.0" }),
  },
}));

mock.saved = saved;
const { Home } = await import("../pages/Home");
const { Gcsim } = await import("../pages/Gcsim");
const { Roster } = await import("../pages/Roster");
const { About } = await import("../About");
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

  it("home: the export date says the month", () => {
    const extras = { ...view.extras, exportedAt: Date.UTC(2026, 11, 27, 12) / 1000 };
    render(<Home t={t} lang="fr" view={{ ...view, extras }} busy={false} error={null} onFile={() => {}} onForget={() => {}} nav={nav} />);
    expect(screen.getByText(new RegExp(`${t.lastImport}.*déc`))).toBeTruthy();
  });

  it("home: no resin, expedition or transformer tile, whose state changes after the export", () => {
    const extras = { ...view.extras, expeditions: [{ character: "Bennett", doneAt: 2 }], transformerReadyAt: 2 };
    render(<Home t={t} lang="fr" view={{ ...view, extras }} busy={false} error={null} onFile={() => {}} onForget={() => {}} nav={nav} />);
    expect(screen.queryByText(t.resin)).toBeNull();
    expect(screen.queryByText(t.expeditions)).toBeNull();
    expect(screen.queryByText("120")).toBeNull();
    expect(screen.queryByText("1/1")).toBeNull();
  });

  it("my teams: ranking, measurements and what slows the team down", async () => {
    render(<Gcsim t={t} lang="fr" view={view} />);
    expect(await screen.findByText(t.gc_measuresTitle)).toBeTruthy();
    expect(screen.getAllByText("Évaporation").length).toBeGreaterThan(0);
    expect(screen.getByText("Bennett · énergie (déchaînement)")).toBeTruthy();
    expect(screen.getByText("2,5 s")).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: t.tab_weapons }));
    expect(await screen.findByText(t.wp_run)).toBeTruthy();
  });

  it("my characters: export as is, and gcsim's final stats", async () => {
    render(<Roster t={t} lang="fr" view={view} selected="Bennett" setSelected={() => {}} nav={nav} />);
    expect(await screen.findByText(t.ro_gcsimStats)).toBeTruthy();
    // The card shows it too: this is about the sheet.
    const sheet = within(document.querySelector<HTMLElement>(".sheet")!);
    expect(await sheet.findByText("20 000")).toBeTruthy();
    expect(screen.getByText("1 / 8 / 9")).toBeTruthy();
    expect(screen.getAllByText(t.ro_gapChar).length).toBe(1);
    expect(await screen.findByText(/Équipe de référence.*Bennett · Xiangling/)).toBeTruthy();
    expect(screen.getByText(t.sv_run)).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: t.tab_weapons }));
    expect(await screen.findByText(t.wp_run)).toBeTruthy();
  });

  it("about: a newer gcsim is shown with its size and published fingerprint before install", async () => {
    render(<About t={t} lang="fr" onClose={() => {}} />);
    fireEvent.click(await screen.findByText(t.up_check));
    expect(await screen.findByText(/gcsim v2\.51\.0 est disponible \(36\.0 Mo\).*abababababababab/)).toBeTruthy();
    expect(screen.getByText(t.up_install)).toBeTruthy();
    expect(screen.queryByText(/Revenir à/)).toBeNull();
  });
});

describe("keyboard", () => {
  it("arrow keys move the focus along a list of buttons", async () => {
    const { onArrows } = await import("../ui");
    render(<div onKeyDown={(e) => onArrows(e, "button")}><button>a</button><button>b</button><button>c</button></div>);
    const [a, b, c] = screen.getAllByRole("button");
    a.focus();
    fireEvent.keyDown(a, { key: "ArrowRight" });
    expect(document.activeElement).toBe(b);
    fireEvent.keyDown(b, { key: "End" });
    expect(document.activeElement).toBe(c);
    fireEvent.keyDown(c, { key: "Home" });
    expect(document.activeElement).toBe(a);
    fireEvent.keyDown(a, { key: "ArrowLeft" });
    expect(document.activeElement).toBe(a);
  });
});

describe("first run", () => {
  it("home without an analysis puts the next setup step forward", async () => {
    mock.saved = null;
    try {
      render(<Home t={t} lang="fr" view={view} busy={false} error={null} onFile={() => {}} onForget={() => {}} nav={nav} />);
      expect(await screen.findByText(t.hm_setupTitle)).toBeTruthy();
      // gcsim is installed in the mock and the rotations are cached: the analysis is next.
      const now = document.querySelector(".gc-step.now");
      expect(now?.textContent).toContain(t.gc_step3);
      expect(screen.getByText(t.hm_continue)).toBeTruthy();
    } finally {
      mock.saved = saved;
    }
  });
});

describe("advice results", () => {
  it("survive a change of tab", async () => {
    render(<Gcsim t={t} lang="fr" view={view} />);
    fireEvent.click(await screen.findByRole("tab", { name: t.tab_weapons }));
    fireEvent.click(await screen.findByText(t.wp_run));
    expect(await screen.findByText(/Ton arme actuelle/)).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: t.tab_overview }));
    expect(screen.queryByText(/Ton arme actuelle/)).toBeNull();
    fireEvent.click(screen.getByRole("tab", { name: t.tab_weapons }));
    expect(screen.getByText(/Ton arme actuelle/)).toBeTruthy();
    expect(screen.queryByText(t.wp_run)).toBeNull();
    expect(screen.getByText(t.adv_rerun)).toBeTruthy();
  });
});
