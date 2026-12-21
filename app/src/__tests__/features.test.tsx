// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ImportView, Ranked, SavedAnalysis } from "../api";
import { fill, strings } from "../i18n";

const makeRanked = (id: string, team: string[], dps: number, erWait = 0): Ranked => ({
  team, entryId: id, description: "Test", submitter: "author", created: 1700000000, publishedDps: dps * 1.1,
  variants: 1, dps, sd: 500, characterDps: Object.fromEntries(team.map((k) => [k, dps / team.length])),
  waits: erWait > 0 ? { [team[0]]: { insufficient_energy: erWait } } : {}, iterations: 1000,
  profile: { reactions: { freeze: 12 }, amplified: {}, elements: { cryo: 0.7, hydro: 0.3 }, auras: {} },
  targets: 1,
});

const saved: SavedAnalysis = {
  fingerprint: "f", created: 1700000000, iterations: 30, current: true,
  analysis: {
    ranked: [
      makeRanked("t-clean", ["Furina", "Skirk"], 120000, 0),
      makeRanked("custom-abc", ["Bennett", "Xiangling"], 85000, 6.5),
    ],
    failed: 0, timedOut: 0, simulated: 2, unequipped: {}, seconds: 3,
    excluded: [{
      team: ["Skirk", "Bennett"], entryId: "t-out", targets: 1, reason: "missingConstellation", dps: 20000, publishedDps: 70000,
      iterations: 30, missingConstellations: 1, cooldownWait: 5.2, limitPct: 50, waitLimit: 3,
    }, {
      team: ["Furina", "Bennett"], entryId: "t-weapon", targets: 1, reason: "missingWeapon", dps: 0, publishedDps: 52700,
      iterations: 0, missingConstellations: 0, cooldownWait: 0, limitPct: 0, waitLimit: 0,
      missingWeapons: [{ character: "Bennett", family: "favonius" }],
    }],
  },
};

const view: ImportView = {
  source: "synthetic",
  summary: { characters: 2, weapons: 2, artifacts: 1 },
  warnings: [],
  audit: {
    characters: [
      {
        key: "Furina", name: "Furina", known: true, element: "hydro", rarity: 5, weaponType: "sword",
        constellation: 0, weapon: { key: "FavoniusSword", name: "Épée de Favonius", rarity: 4, refinement: 5 },
        artifactCount: 1,
      },
      {
        key: "Skirk", name: "Skirk", known: true, element: "cryo", rarity: 5, weaponType: "sword",
        constellation: 0, weapon: { key: "Azurelight", name: "Lumière azurée", rarity: 5, refinement: 1 },
        artifactCount: 0,
      },
    ],
    issues: [],
  },
  builds: {
    Furina: {
      level: 90, ascension: 6, constellation: 0, talents: { auto: 6, skill: 10, burst: 10 },
      weapon: { key: "FavoniusSword", level: 90, ascension: 6, refinement: 5 },
      artifacts: [{
        set: "GoldenTroupe", slot: "flower", level: 20, rarity: 5, mainStat: "hp", mainValue: 4780,
        substats: [["critRate_", 10.5], ["critDMG_", 21.0]],
      }],
      activeSets: [],
    },
    Skirk: {
      level: 90, ascension: 6, constellation: 0, talents: { auto: 9, skill: 9, burst: 9 },
      weapon: { key: "Azurelight", level: 90, ascension: 6, refinement: 1 },
      artifacts: [], activeSets: [],
    },
  },
  gcsimGaps: [],
  gcsimVersion: "v2.50.0",
  actions: [],
  extras: {
    exportedAt: 1700000000, resin: null, abyss: null, theater: null, welkinDays: null,
    realmCurrency: null, transformerReadyAt: null, expeditions: [], savedTeams: [],
  },
  names: {
    Furina: "Furina", Skirk: "Skirk", Bennett: "Bennett", Xiangling: "Xiangling",
    FavoniusSword: "Épée de Favonius", Azurelight: "Lumière azurée", GoldenTroupe: "Troupe dorée",
  },
  data: { gameVersion: "7.2", source: { name: "Genshin Optimizer", commit: "abcdef0", license: "MIT" } },
};

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../api", () => ({
  api: {
    gcsimAbsences: () => Promise.resolve(null),
    gcsimAnalysis: () => Promise.resolve(saved),
    gcsimStatus: () => Promise.resolve({ installed: true, tag: "v2.50.0", pinnedTag: "v2.50.0", size: 1, cached: 10, fetchedAt: 0, durationsKnown: true }),
    gcsimSavedAdvice: () => Promise.resolve(null),
    gcsimCharacterStats: () => Promise.resolve({ stats: { critRate_: 70, critDMG_: 180 }, simVersion: "v2.50.0" }),
    customRotationsList: () => Promise.resolve([]),
  },
}));

import { Gcsim } from "../pages/Gcsim";
import { Roster } from "../pages/Roster";

const nav = { go: () => {}, openCharacter: () => {}, openTeams: () => {} };

afterEach(() => {
  cleanup();
  localStorage.clear();
  sessionStorage.clear();
});

describe("recent power-user features", () => {
  it("Roster searches by equipped weapon/set name and shows Crit Value with its convention written next to it", async () => {
    const t = strings.fr;
    const { rerender } = render(<Roster t={t} lang="fr" view={view} selected={null} setSelected={() => {}} nav={nav} />);
    const input = screen.getByPlaceholderText(t.ro_searchPlaceholder);

    // Search by equipped weapon name ("Favonius") -> finds Furina only.
    fireEvent.change(input, { target: { value: "Favonius" } });
    expect(screen.getByText("Furina")).toBeTruthy();
    expect(screen.queryByText("Skirk")).toBeNull();

    // Search by equipped artifact set name ("Troupe dorée") -> finds Furina only.
    fireEvent.change(input, { target: { value: "Troupe dorée" } });
    expect(screen.getByText("Furina")).toBeTruthy();
    expect(screen.queryByText("Skirk")).toBeNull();

    // 2 * 10.5 + 21.0 = 42 CV, with the formula visible in the drawer.
    rerender(<Roster t={t} lang="fr" view={view} selected="Furina" setSelected={() => {}} nav={nav} />);
    expect((await screen.findAllByText(/42 CV/)).length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText(t.ro_conventions)).toBeTruthy();
  });

  it("shows the constellation alone, never a signature-weapon notation", async () => {
    const t = strings.fr;
    // Skirk wears Azurelight R1, Furina a 4-star weapon: both are simply C0.
    const roster = render(<Roster t={t} lang="fr" view={view} selected="Skirk" setSelected={() => {}} nav={nav} />);
    expect(roster.getAllByText("C0").length).toBeGreaterThanOrEqual(3);
    expect(roster.container.textContent).not.toMatch(/C\dR\d/);
    roster.unmount();
    const teams = render(<Gcsim t={t} lang="fr" view={view} nav={nav} />);
    expect((await teams.findAllByText("C0")).length).toBeGreaterThanOrEqual(2);
    expect(teams.container.textContent).not.toMatch(/C\dR\d/);
  });

  it("Teams lists what was left out of the ranking, with the measured reason", async () => {
    const t = strings.fr;
    render(<Gcsim t={t} lang="fr" view={view} nav={nav} />);
    expect(await screen.findByText(fill(t.gc_excludedTitle, { n: 2 }))).toBeTruthy();
    // Both the rule's thresholds and the measured values are written out.
    const line = screen.getByText(/1 constellation/).textContent ?? "";
    expect(line).toContain("50 %");
    expect(line).toContain("5,2 s");
    // A rotation that was not simulated names the weapon it waits on and the member.
    expect(screen.getByText(fill(t.gc_excludedWeapon, { weapon: t.gc_weaponFavonius, who: "Bennett" }))).toBeTruthy();
  });

  it("Teams filters out ER-stalled teams, toggles favorites, and marks custom- rotations", async () => {
    const t = strings.fr;
    render(<Gcsim t={t} lang="fr" view={view} nav={nav} />);

    // Both teams are listed initially; custom-abc shows the custom tag.
    expect(await screen.findByText(t.gc_customTag)).toBeTruthy();

    // Enabling "Sans blocage ER" hides the ER-stalled team (6.5s wait).
    // The threshold behind the filter is written in its label.
    // The filters are folded behind their toggle, in Current too.
    fireEvent.click(document.querySelector(".tm-filters-toggle") as HTMLElement);
    const noEr = screen.getByLabelText(/moins de 3 s/);
    fireEvent.click(noEr);
    expect(screen.queryByText(t.gc_customTag)).toBeNull();

    // Starring the remaining team persists to localStorage and filters with "Favoris ★".
    const favBtns = screen.getAllByTitle(t.gc_favOnly);
    fireEvent.click(favBtns[0]);
    expect(JSON.parse(localStorage.getItem("miga-fav-teams") ?? "[]")).toContain("t-clean");
  });
});
