// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { BuildView, CharacterRow, CharacterStats, ImportView } from "../api";
import { fill, strings } from "../i18n";

const mock = vi.hoisted(() => ({ stats: (_key: string): Promise<unknown> => new Promise(() => {}), calls: [] as string[] }));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../api", () => ({
  api: {
    gcsimAbsences: () => Promise.resolve(null),
    gcsimAnalysis: () => Promise.resolve(null),
    gcsimCharacterStats: (key: string) => { mock.calls.push(key); return mock.stats(key); },
  },
}));

import { forgetCharacterStats } from "../char_stats";
import { Roster } from "../pages/Roster";

const t = strings.fr;
const nav = { go: () => {}, openCharacter: () => {}, openTeams: () => {} };

/** An invented character: `weapon` null leaves them unarmed. */
const row = (key: string, weapon: string | null, over: Partial<CharacterRow> = {}): CharacterRow => ({
  key, name: key, known: true, element: "hydro", rarity: 5, weaponType: "sword", constellation: 1,
  weapon: weapon ? { key: weapon, name: weapon, rarity: 4, refinement: 5 } : null, artifactCount: 0, ...over,
});
const build = (weapon: string | null, artifacts: BuildView["artifacts"] = [], activeSets: BuildView["activeSets"] = []): BuildView => ({
  level: 80, ascension: 6, constellation: 1, talents: { auto: 2, skill: 9, burst: 10 },
  weapon: weapon ? { key: weapon, level: 90, ascension: 6, refinement: 5 } : null, artifacts, activeSets,
});
const piece = (
  slot: BuildView["artifacts"][number]["slot"], set: string, substats: [string, number][],
  main: [string, number | null] = ["hp", 4780],
): BuildView["artifacts"][number] =>
  ({ set, slot, level: 20, rarity: 5, mainStat: main[0], mainValue: main[1], substats });
const makeView = (rows: CharacterRow[], builds: Record<string, BuildView>, gaps: ImportView["gcsimGaps"] = []): ImportView => ({
  source: "synthetic", summary: { characters: rows.length, weapons: 0, artifacts: 0 }, warnings: [],
  audit: { characters: rows, issues: [] }, builds, gcsimGaps: gaps, gcsimVersion: "v2.50.0", actions: [],
  extras: {
    exportedAt: null, resin: null, abyss: null, theater: null, welkinDays: null, realmCurrency: null,
    transformerReadyAt: null, expeditions: [], savedTeams: [],
  },
  names: { GoldenTroupe: "Troupe dorée", FavoniusSword: "Épée de Favonius" },
  data: { gameVersion: "7.2", source: { name: "Genshin Optimizer", commit: "abcdef0", license: "MIT" } },
}) as ImportView;

/** Furina: 42 + 12 CV over two pieces of the same set, and a third piece without crit. */
const furina = build("FavoniusSword", [
  piece("flower", "GoldenTroupe", [["critRate_", 10.5], ["critDMG_", 21]]),
  piece("plume", "GoldenTroupe", [["critDMG_", 12], ["hp", 300]]),
  piece("sands", "Other", [["hp", 300]]),
], [{ set: "GoldenTroupe", pieces: 2 }]);
const skirk = build("Azurelight", [piece("flower", "Other", [["critDMG_", 60]])]);
const full = () => makeView(
  [row("Furina", "FavoniusSword", { artifactCount: 3 }), row("Skirk", "Azurelight", { artifactCount: 1 }), row("Barbara", null, { rarity: 4 })],
  { Furina: furina, Skirk: skirk, Barbara: build(null) },
);
const answer = (stats: Record<string, number>): CharacterStats => ({ stats, simVersion: "b107b5dc" });
const SIX = { critRate_: 64.04, critDMG_: 171, atk: 1020, hp: 34600, eleMas: 33, enerRech_: 214 };

const show = (view: ImportView) => render(<Roster t={t} lang="fr" view={view} selected={null} setSelected={() => {}} nav={nav} />);
const card = (name: string) => screen.getByText(name).closest<HTMLElement>(".char-card")!;
/** Text with every kind of space made plain: French numbers use no-break ones. */
const text = (el: Element | null) => (el?.textContent ?? "").replace(/\s/g, " ");
const order = () => [...document.querySelectorAll(".char-card .char-name")].map((e) => e.textContent);

beforeEach(() => {
  forgetCharacterStats();
  mock.calls.length = 0;
  mock.stats = () => Promise.resolve(answer(SIX));
});
afterEach(cleanup);

describe("character card", () => {
  it("shows constellation, weapon, gcsim's six stats, sets and CV without opening the sheet", async () => {
    show(full());
    await waitFor(() => expect(text(card("Furina"))).toContain("34 600"));
    const c = card("Furina");
    expect(within(c).getByText("C1")).toBeTruthy();
    expect(text(c)).toContain("2/9/10");
    expect(text(c)).toContain("FavoniusSword R5");
    const shown = [...c.querySelectorAll(".char-stat")].map(text);
    expect(shown).toEqual(["Taux CRIT64,0 %", "DGT CRIT171,0 %", "ATQ1 020", "PV34 600", "Maîtrise33", "Recharge214,0 %"]);
    expect(text(c)).toContain("2p Troupe dorée");
    expect(text(c.querySelector(".char-cv"))).toBe("54 CV");
    // A worn piece without crit substat counts 0; an empty slot has no number.
    expect([...c.querySelectorAll(".char-slot-v")].map(text)).toEqual(["42", "12", "0", "–", "–"]);
    // Read aloud, each number comes with its slot and set.
    expect(text(c.querySelector(".char-slot"))).toBe("Fleur · Troupe dorée : 42");
    expect(text([...c.querySelectorAll(".char-slot")].at(-1)!)).toBe("Diadème · Aucun artefact : –");
  });

  it("counts a CRIT circlet's main stat in the total CV, like Akasha, not in the slot's own number", async () => {
    // Substats 42 + 12 + 0; a CRIT DMG circlet (62.2) adds 62.2, with its own substats (2 × 3,9 = 7,8).
    const withCirclet = build("FavoniusSword", [
      ...furina.artifacts,
      piece("circlet", "Other", [["critRate_", 3.9]], ["critDMG_", 62.2]),
    ], furina.activeSets);
    show(makeView([row("Furina", "FavoniusSword")], { Furina: withCirclet }));
    const c = card("Furina");
    expect(text(c.querySelector(".char-cv"))).toBe("124 CV");
    expect(text([...c.querySelectorAll(".char-slot-v")].at(-1)!)).toBe("7,8");
  });

  it("says when no artifact is worn, instead of a 0 CV", () => {
    show(makeView([row("Furina", "FavoniusSword")], { Furina: build("FavoniusSword") }));
    expect(text(card("Furina"))).toContain(t.ro_noArtifact);
    expect(text(card("Furina"))).not.toContain(t.ro_noSetBonus);
    expect(card("Furina").querySelector(".char-cv")).toBeNull();
  });

  it("waits with « … », never a zero", async () => {
    let end = () => {};
    mock.stats = () => new Promise((r) => { end = () => r(answer(SIX)); });
    show(full());
    expect([...card("Furina").querySelectorAll(".char-stat-v")].map(text)).toEqual(["…", "…", "…", "…", "…", "…"]);
    // Ends the run: the next test's run of the same character would wait for it.
    await waitFor(() => expect(mock.calls).toEqual(["Furina"]));
    cleanup();
    end();
  });

  it("gives the reason when gcsim is missing or fails", async () => {
    mock.stats = () => Promise.reject({ code: "notInstalled" });
    show(full());
    await waitFor(() => expect(text(card("Skirk"))).toContain(t.ro_cardNoGcsim));
    expect(card("Skirk").querySelector(".char-stat")).toBeNull();
    expect(mock.calls).toEqual(["Furina"]);
    cleanup();
    mock.stats = (k) => (k === "Furina" ? Promise.reject({ code: "gcsim", message: "boom" }) : Promise.resolve(answer(SIX)));
    show(full());
    await waitFor(() => expect(text(card("Skirk"))).toContain("34 600"));
    expect(text(card("Furina"))).toContain(t.ro_cardStatsError);
  });

  it("does not ask gcsim for a character it does not know", async () => {
    const v = full();
    show({ ...v, gcsimGaps: [{ kind: "characterUnknown", character: "Furina" }] });
    await waitFor(() => expect(text(card("Skirk"))).toContain("34 600"));
    expect(text(card("Furina"))).toContain(t.ro_gapChar);
    expect(card("Furina").querySelector(".char-stat")).toBeNull();
    expect(mock.calls).toEqual(["Skirk"]);
  });
});

describe("groups and order", () => {
  const openGroup = () => screen.getByRole("button", { name: new RegExp(t.ro_groupUnarmed) });

  it("puts armed characters first and folds the others", async () => {
    show(full());
    expect(text(document.querySelector(".ro-group-h"))).toBe("Équipés · 2");
    expect(order()).toEqual(["Furina", "Skirk"]);
    expect(openGroup().getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(openGroup());
    expect(order()).toEqual(["Furina", "Skirk", "Barbara"]);
    expect(card("Barbara").querySelector(".char-stat")).toBeNull();
    expect(text(card("Barbara"))).toContain("0/5 artefacts");
    fireEvent.click(openGroup());
    expect(order()).toEqual(["Furina", "Skirk"]);
  });

  it("opens the folded group when a search finds someone there", () => {
    show(full());
    fireEvent.change(screen.getByPlaceholderText(t.ro_searchPlaceholder), { target: { value: "Barb" } });
    expect(order()).toEqual(["Barbara"]);
  });

  it("shows everyone when nobody has a weapon", () => {
    show(makeView([row("Barbara", null)], { Barbara: build(null) }));
    expect(order()).toEqual(["Barbara"]);
  });

  it("names the default order, and sorts by total CV", () => {
    show(full());
    const select = screen.getByRole("combobox", { name: t.ro_sortLabel });
    expect(within(select).getByText("Tri : rareté, constellation, nom")).toBeTruthy();
    fireEvent.change(select, { target: { value: "cv" } });
    expect(order()).toEqual(["Skirk", "Furina"]);
  });

  it("puts a character without artifacts last in the CV sort, whatever the rarity", () => {
    show(makeView(
      [row("Jean", "Azurelight"), row("Bennett", "Azurelight", { rarity: 4 })],
      { Jean: build("Azurelight"), Bennett: build("Azurelight", [piece("sands", "Other", [["hp", 300]])]) },
    ));
    fireEvent.change(screen.getByRole("combobox", { name: t.ro_sortLabel }), { target: { value: "cv" } });
    expect(order()).toEqual(["Bennett", "Jean"]);
  });

  it("puts characters without a weapon first when sorting by what is missing", () => {
    show(full());
    fireEvent.change(screen.getByRole("combobox", { name: t.ro_sortLabel }), { target: { value: "incomplete" } });
    expect(order()[0]).toBe("Barbara");
  });

  it("the sheet's arrows stay within the cards shown", () => {
    const sheet = (selected: string) => render(<Roster t={t} lang="fr" view={full()} selected={selected} setSelected={() => {}} nav={nav} />);
    // Skirk is the last card: Barbara's group is folded.
    sheet("Skirk");
    expect(screen.queryByRole("button", { name: t.ro_nextChar })).toBeNull();
    expect(screen.getByRole("button", { name: t.ro_prevChar })).toBeTruthy();
    cleanup();
    // Opened from another page, an unarmed character still has neighbours.
    sheet("Barbara");
    expect(screen.getByRole("button", { name: t.ro_prevChar })).toBeTruthy();
  });

  it("sorts by a gcsim stat, highest first, a missing value last", async () => {
    mock.stats = (k) => (k === "Furina" ? Promise.reject({ code: "gcsim", message: "x" }) : Promise.resolve(answer({ ...SIX, hp: k === "Skirk" ? 10 : 20 })));
    show(makeView(
      [row("Furina", "FavoniusSword"), row("Skirk", "Azurelight"), row("Bennett", "Azurelight")],
      { Furina: furina, Skirk: skirk, Bennett: skirk },
    ));
    await waitFor(() => expect(mock.calls.length).toBe(3));
    fireEvent.change(screen.getByRole("combobox", { name: t.ro_sortLabel }), { target: { value: "hp" } });
    await waitFor(() => expect(order()).toEqual(["Bennett", "Skirk", "Furina"]));
  });

  it("says once where the numbers come from, with the gcsim version and not its commit", async () => {
    show(full());
    expect(await screen.findByText(fill(t.ro_cardsNote, { v: "v2.50.0" }))).toBeTruthy();
    cleanup();
    render(<Roster t={t} lang="fr" view={full()} selected="Furina" setSelected={() => {}} nav={nav} />);
    expect(await screen.findByText(fill(t.ro_gcsimNote, { v: "v2.50.0" }))).toBeTruthy();
  });
});
