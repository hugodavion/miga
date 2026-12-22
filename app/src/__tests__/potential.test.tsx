// @vitest-environment jsdom
// Potential mode: teams grouped by main DPS, "Optimiser" on demand, the two kinds of
// DPS told apart, and nothing invented for a team that was not optimised.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ImportView, PotentialBuild, Ranked, SavedAnalysis } from "../api";
import { fill, strings } from "../i18n";
import { num } from "../ui";

const t = strings.fr;

/** A ranked team: `carry` deals most of the damage. */
const team = (id: string, members: string[], carry: string, dps: number): Ranked => ({
  team: members, entryId: id, description: "Test", submitter: "author", created: 1700000000, publishedDps: dps,
  variants: 1, dps, sd: 500, iterations: 30, targets: 1, waits: {},
  characterDps: Object.fromEntries(members.map((k) => [k, k === carry ? dps * 0.7 : dps * 0.1])),
  profile: { reactions: {}, amplified: {}, elements: {}, auras: {} },
});

const analysis = (ranked: Ranked[], ownedWeaponsOnly = false): SavedAnalysis => ({
  fingerprint: "f", created: 1700000000, iterations: 30, current: true,
  analysis: { ranked, failed: 0, timedOut: 0, simulated: ranked.length, unequipped: {}, seconds: 3, ownedWeaponsOnly },
});

const FURINA = ["Furina", "Skirk", "Bennett", "Xiangling"];
const SKIRK = ["Skirk", "Bennett", "Xiangling", "Zhongli"];
// Four teams of one main DPS (only the three best are shown) and one of another.
const ALL = [
  team("a1", FURINA, "Furina", 100000), team("a2", FURINA, "Furina", 90000), team("a3", FURINA, "Furina", 80000),
  team("a4", FURINA, "Furina", 70000), team("b1", SKIRK, "Skirk", 60000),
];
// With "my weapons only": the teams whose weapons are not owned are gone.
const OWNED_ONLY = [ALL[0], ALL[4]];

const build = (entryId: string, dps: number, notOptimizable: PotentialBuild["notOptimizable"] = null, gear?: PotentialBuild["gear"]): PotentialBuild => ({
  entryId, team: FURINA, dps, sd: 300, iterations: 1000, members: [], created: 10, notOptimizable, gear,
});
const GEAR: PotentialBuild["gear"] = [
  { character: "Furina", weapon: "W1", refinement: 1, sets: [{ set: "S1", pieces: 4 }] },
  { character: "Skirk", weapon: "W2", refinement: 5, sets: [{ set: "S1", pieces: 2 }, { set: "S2", pieces: 2 }] },
];
const gearText = () => document.querySelector(".tm-gear")?.textContent ?? "";

const mocks = vi.hoisted(() => ({
  builds: {} as Record<string, unknown>,
  analysisFor: (_owned: boolean): unknown => null,
  currentFor: (): unknown => null,
  absences: null as unknown,
  optimize: undefined as unknown as ReturnType<typeof vi.fn>,
  analysisCalls: [] as unknown[][],
  weapons: undefined as unknown as ReturnType<typeof vi.fn>,
  viewCalls: [] as unknown[][],
  adviceReads: [] as string[],
  installed: true,
  cached: 10,
  install: undefined as unknown as ReturnType<typeof vi.fn>,
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../api", () => {
  mocks.optimize = vi.fn(() => Promise.resolve([]));
  mocks.weapons = vi.fn(() => Promise.resolve([]));
  mocks.install = vi.fn(() => { mocks.installed = true; return Promise.resolve(); });
  return {
    api: {
      gcsimAnalysis: (potential: boolean, owned?: boolean) => {
        mocks.analysisCalls.push([potential, owned]);
        return Promise.resolve(potential ? mocks.analysisFor(!!owned) : mocks.currentFor());
      },
      gcsimStatus: () => Promise.resolve({ installed: mocks.installed, tag: "v2.50.0", pinnedTag: "v2.50.0", size: 1, cached: mocks.cached, fetchedAt: 0, durationsKnown: true }),
      kqmSync: () => { mocks.cached = 11; return Promise.resolve(11); },
      gcsimInstall: () => (mocks.install as unknown as () => unknown)(),
      gcsimSavedAdvice: (kind: string) => { mocks.adviceReads.push(kind); return Promise.resolve(null); },
      gcsimCharacterStats: () => Promise.resolve({ stats: {}, simVersion: "v2.50.0" }),
      customRotationsList: () => Promise.resolve([]),
      gcsimAbsences: () => Promise.resolve(mocks.absences),
      gcsimPotentialBuilds: () => Promise.resolve(mocks.builds),
      gcsimOptimize: (ids: string[]) => (mocks.optimize as unknown as (i: string[]) => unknown)(ids),
      gcsimWeapons: (...a: unknown[]) => (mocks.weapons as unknown as (...x: unknown[]) => unknown)(...a),
      gcsimPotentialBuild: () => Promise.resolve(null),
      gcsimAnalyze: () => Promise.resolve(null),
      gcsimCancel: () => Promise.resolve(),
      gcsimView: (...a: unknown[]) => { mocks.viewCalls.push(a); return Promise.resolve(); },
    },
  };
});

import { setPotentialMode } from "../analysis_store";
import { activeFilterCount, Gcsim } from "../pages/Gcsim";
import { Home } from "../pages/Home";
import { Roster } from "../pages/Roster";

const names = Object.fromEntries(["Furina", "Skirk", "Bennett", "Xiangling", "Zhongli"].map((k) => [k, k]));
const view = {
  source: "synthetic", summary: { characters: 5, weapons: 0, artifacts: 0 }, warnings: [],
  audit: { characters: Object.keys(names).map((k) => ({ key: k, name: k, known: true, element: "hydro", rarity: 5, weaponType: "sword", constellation: 0, weapon: null, artifactCount: 0 })), issues: [] },
  builds: { Furina: { key: "Furina", level: 90, ascension: 6, constellation: 0, talents: { auto: 9, skill: 9, burst: 9 }, weapon: null, artifacts: [], activeSets: [] } }, gcsimGaps: [], gcsimVersion: "v2.50.0", actions: [],
  extras: { exportedAt: 1700000000, resin: null, abyss: null, theater: null, welkinDays: null, realmCurrency: null, transformerReadyAt: null, expeditions: [], savedTeams: [] },
  names, data: { gameVersion: "7.2", source: { name: "x", commit: "x", license: "MIT" } },
} as unknown as ImportView;

const nav = { go: () => {}, openCharacter: () => {}, openTeams: () => {} };
const rows = () => document.querySelectorAll(".tm-row").length;
/** Opens (or closes) the folded filters. */
const toggleFilters = () => fireEvent.click(document.querySelector(".tm-filters-toggle") as HTMLElement);

beforeEach(() => {
  mocks.builds = {};
  mocks.installed = true;
  mocks.cached = 10;
  mocks.adviceReads = [];
  mocks.currentFor = () => null;
  mocks.absences = null;
  mocks.analysisCalls = [];
  mocks.viewCalls = [];
  mocks.analysisFor = (owned) => analysis(owned ? OWNED_ONLY : ALL, owned);
  mocks.optimize.mockClear();
  mocks.weapons.mockClear();
  sessionStorage.clear();
});
afterEach(() => { cleanup(); localStorage.clear(); sessionStorage.clear(); });

// A new M.I.G.A. can ship another gcsim (or an antivirus can remove it): the saved
// ranking is still shown, and the way to go on must be on the same screen.
describe("a saved ranking without gcsim or rotations", () => {
  it("offers to install gcsim, then to run the analysis again", async () => {
    mocks.installed = false;
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    expect(screen.queryByText(t.gc_reanalyze)).toBeNull();
    fireEvent.click(screen.getByText(t.gc_install));
    expect(mocks.install).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(screen.getByText(t.gc_reanalyze)).toBeTruthy());
    expect(screen.queryByText(t.gc_install)).toBeNull();
  });

  it("names the gcsim the ranking was measured with, not the one in use now", async () => {
    const old = mocks.analysisFor;
    mocks.analysisFor = (owned) => ({ ...(old(owned) as object), current: false, gcsimTag: "v2.49.0" });
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    await waitFor(() => expect(document.body.textContent).toContain("gcsim v2.49.0"));
    expect(document.querySelector(".tm-main, .tm-detail")?.textContent ?? "").not.toContain("gcsim v2.50.0");
  });

  it("offers to fetch the rotations when there are none", async () => {
    mocks.cached = 0;
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    expect(screen.getByText(t.gc_sync)).toBeTruthy();
  });
});

describe("fetching the rotations again", () => {
  it("asks again which builds and test results still hold", async () => {
    mocks.builds = { a1: build("a1", 82000) };
    sessionStorage.setItem("teams-tab", "weapons");
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    await waitFor(() => expect(mocks.adviceReads.length).toBeGreaterThan(0));
    // The rotation of a1 changed: its build no longer holds.
    mocks.builds = {};
    mocks.adviceReads = [];
    fireEvent.click(screen.getAllByText(t.gc_resync)[0]);
    await waitFor(() => expect(document.querySelector(".tm-list, .tm-page")?.textContent).not.toContain(t.gc_withGear));
    await waitFor(() => expect(mocks.adviceReads.length).toBeGreaterThan(0));
  });
});

describe("Potential teams", () => {
  it("Potential groups teams by main DPS and shows three per carry", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4)); // 3 of Furina's 4 + Skirk's 1
    expect(screen.getByText(fill(t.gc_carryGroup, { who: "Furina", n: 3 }))).toBeTruthy();
    expect(screen.getByText(fill(t.gc_carryGroupOne, { who: "Skirk" }))).toBeTruthy();
  });

  it("each DPS says which build it measures", async () => {
    mocks.builds = { a1: build("a1", 82000) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    // Every team has the published-build DPS; only the optimised one adds the other.
    const line = () => Array.from(document.querySelectorAll(".tm-pot-line")).map((e) => e.textContent ?? "");
    await waitFor(() => expect(line().length).toBe(4));
    expect(line().filter((x) => x.includes(t.gc_pubBuild)).length).toBe(4);
    expect(line().filter((x) => x.includes(t.gc_withGear)).length).toBe(1);
    expect(line().filter((x) => x.includes(t.gc_notOptimised)).length).toBe(3);
  });

  it("Optimise buttons exist per carry and for all, and ask for confirmation of nothing else", async () => {
    const confirm = vi.spyOn(window, "confirm");
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    expect(screen.getAllByText(t.gc_optimise).length).toBe(4); // one per team
    fireEvent.click(screen.getByText(fill(t.gc_optimiseCarry, { n: 3 })));
    expect(mocks.optimize).toHaveBeenLastCalledWith(["a1", "a2", "a3"]);
    cleanup();
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    fireEvent.click(await screen.findByText(t.gc_optimiseAll));
    expect(mocks.optimize).toHaveBeenLastCalledWith(["a1", "a2", "a3", "b1"]);
    expect(confirm).not.toHaveBeenCalled();
  });

  it("the weapons box is unchecked by default and hides teams without owned weapons", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    const box = (await screen.findByLabelText(t.gc_ownedOnly)) as HTMLInputElement;
    expect(box.checked).toBe(false);
    await waitFor(() => expect(rows()).toBe(4));
    fireEvent.click(box);
    await waitFor(() => expect(rows()).toBe(2));
    expect(mocks.analysisCalls.some((c) => c[0] === true && c[1] === true)).toBe(true);
  });

  it("a not-optimisable team shows its reason", async () => {
    mocks.builds = { a2: build("a2", 0, { kind: "noRequiredWeapon", character: "Furina", needle: "favonius" }) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    expect(await screen.findByText(fill(t.gc_notOptNoWeapon, { needle: "favonius", who: "Furina" }))).toBeTruthy();
  });

  it("no refine-top button: the ranking only shows gcsim's measure of the player's build", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(4));
    expect(screen.queryByText(/Affiner le Top/)).toBeNull();
    expect(document.body.textContent).not.toMatch(/solveur\)/);
  });

  it("advice tabs in Potential ask to optimise first on a non-optimised team", async () => {
    sessionStorage.setItem("teams-tab", "weapons");
    render(<Gcsim t={t} lang="fr" view={view} potential entryId="a1" nav={nav} />);
    expect(await screen.findByText(t.gc_optimizeFirst)).toBeTruthy();
    expect(mocks.weapons).not.toHaveBeenCalled();
  });
});

describe("Potential gear in the list", () => {
  it("an optimised team lists each member's weapon and sets", async () => {
    mocks.builds = { a1: build("a1", 82000, null, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(gearText()).toContain("W1 R1"));
    expect(gearText()).toContain("W2 R5");
    expect(gearText()).toContain("S1 4");
    expect(gearText()).toContain("S1 2 + S2 2");
  });

  it("the gear lines say the same piece can serve two teams", async () => {
    mocks.builds = { a1: build("a1", 82000, null, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-gear")?.getAttribute("title")).toBe(t.gc_sameGearNote));
  });

  it("the same-piece note is reachable without a mouse: focusable block, note in the page, linked to it", async () => {
    mocks.builds = { a1: build("a1", 82000, null, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-gear")).not.toBeNull());
    const block = document.querySelector(".tm-gear") as HTMLElement;
    // Tab reaches it (a title alone never shows on keyboard focus).
    expect(block.getAttribute("tabindex")).toBe("0");
    const noteId = block.getAttribute("aria-describedby");
    expect(noteId).toBeTruthy();
    const note = document.getElementById(noteId!);
    expect(note?.textContent).toBe(t.gc_sameGearNote);
    expect(block.contains(note)).toBe(true);
  });

  it("two optimised teams give their notes different ids", async () => {
    mocks.builds = { a1: build("a1", 82000, null, GEAR), b1: build("b1", 61000, null, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(document.querySelectorAll(".tm-gear").length).toBe(2));
    const ids = [...document.querySelectorAll(".tm-gear")].map((b) => b.getAttribute("aria-describedby"));
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("a team not yet optimised shows no gear, only its button", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(screen.getAllByText(t.gc_optimise).length).toBeGreaterThan(0));
    expect(document.querySelector(".tm-gear")).toBeNull();
  });

  it("an optimised team without gear data shows its DPS and no line", async () => {
    mocks.builds = { a1: build("a1", 82000) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-pot-line")?.textContent).toContain(num(82000, "fr")));
    expect(document.querySelector(".tm-gear")).toBeNull();
  });

  it("a not optimisable team shows its reason and no gear", async () => {
    mocks.builds = { a1: build("a1", 0, { kind: "noBuild", character: "Furina" }, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-pot-line .warn")).not.toBeNull());
    expect(document.querySelector(".tm-gear")).toBeNull();
  });

  it("the group button says how many teams are left", async () => {
    mocks.builds = { a1: build("a1", 82000, null, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    expect(await screen.findByText(fill(t.gc_optimiseRest, { n: 2 }))).toBeTruthy();
  });

  it("the group button counts the teams left once one is optimised", async () => {
    mocks.builds = { a1: build("a1", 82000, null, GEAR), a2: build("a2", 81000, null, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    expect(await screen.findByText(t.gc_optimiseRestOne)).toBeTruthy();
  });
});

describe("Potential detail", () => {
  it("an optimised team shows the DPS with the player's gear as the big number", async () => {
    mocks.builds = { a1: build("a1", 82000) };
    render(<Gcsim t={t} lang="fr" view={view} potential entryId="a1" nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-big")?.textContent).toBe(num(82000, "fr")));
    const box = document.querySelector(".tm-detail-dps")?.textContent ?? "";
    expect(box).toContain(t.gc_withGear);
    expect(box).toContain(t.gc_pubBuild);
    expect(box).toContain(num(100000, "fr"));
  });

  it("the comparison with Current is against the big number", async () => {
    mocks.builds = { a1: build("a1", 82000) };
    // Current measures the same team at 41 000: 41 000 − 82 000 = −41 000 (−50 %).
    mocks.currentFor = () => analysis(ALL.map((r) => (r.entryId === "a1" ? { ...r, dps: 41000 } : r)));
    render(<Gcsim t={t} lang="fr" view={view} potential entryId="a1" nav={nav} />);
    // Compared as text: getByText would normalise the no-break spaces on one side only.
    const want = fill(t.gc_otherModeCur, { dps: num(41000, "fr"), delta: `−${num(41000, "fr")} · −50 %` }).replace(/\s/g, " ");
    await waitFor(() => expect(Array.from(document.querySelectorAll("button")).map((b) => (b.textContent ?? "").replace(/\s/g, " "))).toContain(want));
  });

  it("a team not optimised keeps the published build as the big number", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential entryId="a1" nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-big")?.textContent).toBe(num(100000, "fr")));
  });
});

describe("Potential keeps the best measure", () => {
  // The player's current gear beats the published build: the ranking holds it.
  const mine = (r: Ranked): Ranked => ({ ...r, ownGear: true, own: { dps: r.dps, sd: r.sd, iterations: 1000 } });

  it("says the number is the current gear's, and its tools work on that gear", async () => {
    mocks.analysisFor = () => analysis([mine(ALL[0])]);
    sessionStorage.setItem("teams-tab", "weapons");
    render(<Gcsim t={t} lang="fr" view={view} potential entryId="a1" nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-big")?.textContent).toBe(num(100000, "fr")));
    const box = document.querySelector(".tm-detail-dps")?.textContent ?? "";
    expect(box).toContain(t.gc_ownGear);
    expect(box).not.toContain(t.gc_pubBuild);
    const line = document.querySelector(".tm-pot-line")?.textContent ?? "";
    expect(line).toContain(t.gc_ownGear);
    expect(line).not.toContain(t.gc_pubBuild);
    // The gear is known: nothing to optimise before testing weapons.
    expect(screen.queryByText(t.gc_optimizeFirst)).toBeNull();
  });

  it("an optimised build under the current gear does not replace it", async () => {
    mocks.analysisFor = () => analysis([{ ...ALL[0], own: { dps: 90000, sd: 400, iterations: 1000 } }]);
    mocks.builds = { a1: build("a1", 82000, null, GEAR) };
    render(<Gcsim t={t} lang="fr" view={view} potential entryId="a1" nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-big")?.textContent).toBe(num(90000, "fr")));
    const box = document.querySelector(".tm-detail-dps")?.textContent ?? "";
    expect(box).toContain(t.gc_ownGear);
    // The published build did better still, and stays named next to it.
    expect(box).toContain(num(100000, "fr"));
    expect(box).toContain(t.gc_pubBuild);
    // The optimised weapons are not what this number was measured with.
    expect(document.querySelector(".tm-gear")).toBeNull();
  });
});

describe("Potential detail says nothing about a gear it did not measure", () => {
  // Measures to break down, and a published DPS to compare with.
  const measured = (r: Ranked): Ranked => ({ ...r, publishedDps: 90000, profile: { ...r.profile, elements: { pyro: 1 } } });
  const open = async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential entryId="a1" nav={nav} />);
    await waitFor(() => expect(document.querySelector(".tm-big")).toBeTruthy());
  };
  const detail = () => document.querySelector(".tm-detail")?.textContent ?? "";
  const viewer = () => screen.queryByText(t.src_view);

  it("a published-build team is not 'your builds', 'you' or viewable", async () => {
    mocks.analysisFor = () => analysis([measured(ALL[0])]);
    await open();
    expect(detail()).toContain(fill(t.gc_measuresNotePub, { it: ALL[0].iterations }));
    expect(detail()).not.toContain(fill(t.gc_measuresNote, { it: ALL[0].iterations }));
    expect(detail()).not.toContain(t.gc_reachMore.split("{")[0]);
    // The viewer only plays the current or the optimised gear: there is neither here.
    expect(viewer()).toBeNull();
  });

  it("a current-gear team opens in the viewer with that gear", async () => {
    mocks.analysisFor = () => analysis([{ ...measured(ALL[0]), ownGear: true, own: { dps: ALL[0].dps, sd: 500, iterations: 1000 } }]);
    await open();
    expect(detail()).toContain(fill(t.gc_measuresNote, { it: ALL[0].iterations }));
    expect(detail()).toContain(t.gc_reachMore.split("{")[0]);
    fireEvent.click(viewer() as HTMLElement);
    fireEvent.click(screen.getByText(t.src_viewGo));
    expect(mocks.viewCalls).toEqual([["a1", false]]);
  });

  it("the copied summary carries the number on screen and says which gear it is", async () => {
    const write = vi.fn((_text: string) => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { value: { writeText: write }, configurable: true });
    mocks.analysisFor = () => analysis([measured(ALL[0])]);
    mocks.builds = { a1: build("a1", 182000, null, GEAR) };
    await open();
    await waitFor(() => expect(document.querySelector(".tm-big")?.textContent).toBe(num(182000, "fr")));
    fireEvent.click(screen.getByText(t.gc_copySummary));
    const text = write.mock.calls[0][0];
    expect(text).toContain(num(182000, "fr"));
    expect(text).toContain(t.gc_withGear);
    // Who deals what was measured on another gear: not mixed with this number.
    expect(text).not.toContain("•");
  });
});

describe("Potential on the character sheet", () => {
  it("works on the current gear when that is the team's best measure", async () => {
    mocks.analysisFor = () => analysis([{ ...ALL[0], ownGear: true, own: { dps: ALL[0].dps, sd: 500, iterations: 1000 } }]);
    render(<Roster t={t} lang="fr" view={view} selected="Furina" setSelected={() => {}} charCtx={{ entryId: "a1", potential: true }} nav={nav} />);
    expect(await screen.findByText(t.gc_potOwnNote)).toBeTruthy();
    expect(screen.queryByText(t.ro_notOptimised)).toBeNull();
  });
});

describe("Owned characters that cannot be in any team", () => {
  const fetchedAt = 1700000000;
  const date = new Date(fetchedAt * 1000).toLocaleDateString("fr");
  const squash = (x: string) => x.replace(/\s+/g, " ");
  const page = () => squash(document.body.textContent ?? "");

  it("the teams page names them, each with its reason", async () => {
    mocks.absences = { fetchedAt, characters: {
      Zhongli: { kind: "noRotation" },
      Bennett: { kind: "missingTeammates", missing: ["Xiangling"] },
      Skirk: { kind: "unknownToGcsim" },
    } };
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(page()).toContain(squash(fill(t.abs_title, { n: 3 }))));
    expect(page()).toContain(squash(fill(t.abs_noRotation, { name: "Zhongli", date })));
    expect(page()).toContain(squash(fill(t.abs_missing, { name: "Bennett", who: "Xiangling" })));
    expect(page()).toContain(squash(fill(t.abs_unknown, { name: "Skirk", tag: "v2.50.0" })));
  });

  it("the character sheet gives the reason instead of asking to run an analysis", async () => {
    mocks.absences = { fetchedAt, characters: { Furina: { kind: "noRotation" } } };
    mocks.analysisFor = () => analysis([]);
    render(<Roster t={t} lang="fr" view={view} selected="Furina" setSelected={() => {}} nav={nav} />);
    await waitFor(() => expect(page()).toContain(squash(fill(t.abs_noRotation, { name: "Furina", date }))));
    expect(page()).not.toContain(squash(fill(t.ro_optNoTeam, { name: "Furina" })));
  });
});

describe("The no-rotation reason", () => {
  // Rotations appear on KQM all the time: the reason is only as fresh as the last read.
  it("points at the button that reads them again, in both languages", () => {
    for (const s of Object.values(strings)) expect(s.abs_noRotation).toContain(s.gc_resync);
  });
});

describe("Potential elsewhere", () => {
  it("Home puts Recompute first when the ranking is out of date", async () => {
    mocks.analysisFor = () => ({ ...(analysis(ALL) as SavedAnalysis), current: false });
    setPotentialMode(true);
    render(<Home {...({ t, lang: "fr", view, nav } as unknown as Parameters<typeof Home>[0])} />);
    const redo = await screen.findByText(t.gc_reanalyze);
    expect(redo.className.split(" ")).not.toContain("ghost");
    expect(screen.getByText(t.hm_openTeams).className.split(" ")).toContain("ghost");
    setPotentialMode(false);
  });

  it("Home top 5 in Potential says which build each number measures", async () => {
    mocks.analysisFor = () => analysis(ALL.map((r, i) => (i === 1 ? { ...r, ownGear: true } : r)));
    setPotentialMode(true);
    render(<Home {...({ t, lang: "fr", view, nav } as unknown as Parameters<typeof Home>[0])} />);
    expect(await screen.findByText(t.hm_pubBuildNote)).toBeTruthy();
    const runners = Array.from(document.querySelectorAll(".hm-top-row")).map((e) => e.textContent ?? "");
    expect(runners[0]).toContain(t.gc_ownGear);
    expect(runners[1]).toContain(t.gc_pubBuild);
    setPotentialMode(false);
  });

  it("Roster says \"pas encore optimisé\" without a stored build", async () => {
    render(<Roster t={t} lang="fr" view={view} selected="Furina" setSelected={() => {}} charCtx={{ entryId: "a1", potential: true }} nav={nav} />);
    expect(await screen.findByText(t.ro_notOptimised)).toBeTruthy();
  });
});

describe("Full-energy filter", () => {
  // `b1` (Skirk's only team) is an author rotation that starts a character at 0 energy.
  const zero = () => ALL.map((r) => (r.entryId === "b1" ? { ...r, assumptions: { startEnergy: { Skirk: 0 } } } : r));

  it("hides rotations that do not start with full energy by default, and says how many", async () => {
    mocks.analysisFor = () => analysis(zero());
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(3)); // Furina's three best; b1 is hidden
    toggleFilters();
    const box = screen.getByLabelText(t.gc_fullEnergyOnly) as HTMLInputElement;
    expect(box.checked).toBe(true);
    expect(screen.getAllByText(fill(t.gc_fullEnergyHidden, { n: 1 })).length).toBeGreaterThan(0);
  });

  it("numbers only the teams the filter keeps, as Home and My characters do", async () => {
    // The best team of all is a hidden one: what is shown still starts at #1.
    mocks.analysisFor = () => analysis(ALL.map((r) => (r.entryId === "a1" ? { ...r, assumptions: { startEnergy: { Furina: 0 } } } : r)));
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    const medals = () => [...document.querySelectorAll(".tm-medal")].map((m) => m.textContent);
    await waitFor(() => expect(medals()[0]).toBe("1"));
    toggleFilters();
    fireEvent.click(screen.getByLabelText(t.gc_fullEnergyOnly));
    // With the hidden team back, it takes #1 again.
    await waitFor(() => expect(medals()).toContain("2"));
    expect(medals()[0]).toBe("1");
    expect(rows()).toBeGreaterThan(0);
  });

  it("shows them again when the box is unchecked", async () => {
    mocks.analysisFor = () => analysis(zero());
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(3));
    toggleFilters();
    fireEvent.click(screen.getByLabelText(t.gc_fullEnergyOnly));
    await waitFor(() => expect(rows()).toBe(4)); // b1 is back
    expect(sessionStorage.getItem("teams-full-energy")).toBe("0");
  });

  it("\"Reset filters\" puts the box back to its default (checked)", async () => {
    mocks.analysisFor = () => analysis(zero());
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBe(3));
    toggleFilters();
    fireEvent.click(screen.getByLabelText(t.gc_fullEnergyOnly));
    await waitFor(() => expect(rows()).toBe(4));
    fireEvent.click(screen.getAllByText(t.gc_resetFilters)[0]);
    await waitFor(() => expect(rows()).toBe(3));
    expect((screen.getByLabelText(t.gc_fullEnergyOnly) as HTMLInputElement).checked).toBe(true);
  });
});

describe("Folded filters", () => {
  const defaults = { withChar: "", excludedChars: [] as string[], reactionFilter: "", onePerCarry: false, favOnly: false, customOnly: false, noErStall: false, fullOnly: true, sortBy: "dps" };

  it("counts one per active setting, each excluded member counting once", () => {
    expect(activeFilterCount(defaults)).toBe(0);
    expect(activeFilterCount({ ...defaults, fullOnly: false, excludedChars: ["Bennett", "Zhongli"] })).toBe(3);
  });

  it("does not count a setting whose box is not shown", () => {
    // "Custom only" is shown only when the ranking holds custom rotations; "one per carry" only in Current.
    expect(activeFilterCount({ ...defaults, customOnly: true, onePerCarry: true }, { customShown: false, carryShown: false })).toBe(0);
    expect(activeFilterCount({ ...defaults, customOnly: true, onePerCarry: true })).toBe(2);
  });

  it("are folded and say how many are active", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBeGreaterThan(0));
    expect(screen.queryByLabelText(t.gc_fullEnergyOnly)).toBeNull();
    expect(document.querySelector(".tm-filters-toggle")?.textContent).toBe(t.gc_filters);
    toggleFilters();
    fireEvent.click(screen.getByLabelText(t.gc_fullEnergyOnly));
    await waitFor(() => expect(document.querySelector(".tm-filters-toggle")?.textContent).toBe(t.gc_filtersOne));
  });

  it("the owned-only help is a tooltip", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBeGreaterThan(0));
    expect(screen.queryByText(t.gc_ownedOnlyHelp)).toBeNull();
    expect(document.querySelector(`[title="${t.gc_ownedOnlyHelp}"]`)).not.toBeNull();
  });

  it("a folded filter that hides every team still offers the reset", async () => {
    render(<Gcsim t={t} lang="fr" view={view} potential nav={nav} />);
    await waitFor(() => expect(rows()).toBeGreaterThan(0));
    toggleFilters();
    fireEvent.click(screen.getByLabelText(new RegExp(t.gc_favOnly.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))));
    toggleFilters();
    await waitFor(() => expect(screen.getByText(t.gc_noMatch)).toBeTruthy());
    expect(screen.getAllByText(t.gc_resetFilters).length).toBeGreaterThan(0);
  });
});
