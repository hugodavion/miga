// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import type { Ranked } from "../api";
import { strings } from "../i18n";
import { reactionName, elementName, auraName } from "../names";
import { abyssPairs } from "../pairs";
import { startsFull } from "../energy";
import { errorText, num, problemText, revealCurrentTab, teamOptionLabel } from "../ui";

describe("revealCurrentTab", () => {
  const navWith = (current: number | null) => {
    const nav = document.createElement("nav");
    const buttons = [0, 1, 2].map((i) => {
      const b = document.createElement("button");
      if (i === current) b.setAttribute("aria-current", "page");
      b.scrollIntoView = vi.fn();
      nav.appendChild(b);
      return b;
    });
    return { nav, buttons };
  };
  it("scrolls the open tab into the visible part of a narrow, scrolling menu", () => {
    const { nav, buttons } = navWith(2);
    revealCurrentTab(nav);
    expect(buttons[2].scrollIntoView).toHaveBeenCalledWith({ inline: "nearest", block: "nearest" });
    expect(buttons[0].scrollIntoView).not.toHaveBeenCalled();
  });
  it("does nothing when no tab is open or the menu is missing", () => {
    const { nav, buttons } = navWith(null);
    revealCurrentTab(nav);
    revealCurrentTab(null);
    expect(buttons.every((b) => !(b.scrollIntoView as ReturnType<typeof vi.fn>).mock.calls.length)).toBe(true);
  });
});

describe("teamOptionLabel", () => {
  const n = (k: string) => k;
  const nb = (s: string) => s.replace(/\s/g, " ");
  it("puts the DPS and the role first, so a menu too narrow for the team cuts the last member, not the number", () => {
    const label = nb(teamOptionLabel(["Neuvillette", "Furina", "Skirk", "Escoffier"], 106315, "DPS principal", n, "fr"));
    expect(label).toBe("106 315 DPS · DPS principal — Neuvillette · Furina · Skirk · Escoffier");
  });
  it("without a role, only the DPS comes before the team", () => {
    expect(nb(teamOptionLabel(["A", "B"], 90000, null, n, "fr"))).toBe("90 000 DPS — A · B");
  });
});

const fr = strings.fr;
const en = strings.en;
const name = (k: string) => ({ Vesna: "Vesna", NoblesseOblige: "Noblesse Oblige" })[k] ?? k;

describe("num", () => {
  it("keeps thousands apart with a space the display font has", () => {
    expect(num(106181.4, "fr")).toBe("106 181");
    expect(num(106181.4, "fr")).not.toContain(" ");
    expect(num(1234.5, "en")).toBe("1,235");
  });
});

describe("errorText", () => {
  it("explains each command error in the player's language", () => {
    expect(errorText(fr, { code: "notInstalled" })).toBe(fr.err_notInstalled);
    expect(errorText(en, { code: "cancelled" })).toBe(en.err_cancelled);
    expect(errorText(fr, { code: "timeout", seconds: 120 })).toContain("120");
    expect(errorText(fr, { code: "gcsim", message: "bad config" })).toContain("bad config");
    expect(errorText(fr, { code: "incompatible", tag: "v9", mismatches: ["eleMas: None"] })).toContain("eleMas: None");
    expect(errorText(fr, { code: "notSimulable", problems: [{ kind: "characterUnknown", character: "Vesna" }] }, name))
      .toContain("Vesna");
  });
  it("shows unknown shapes as they are", () => {
    expect(errorText(fr, "plain text")).toBe("plain text");
    expect(errorText(fr, { code: "other", message: "x" })).toBe("x");
  });
  it("names the piece gcsim does not know", () => {
    expect(problemText(fr, { kind: "setUnknown", character: "Bennett", set: "NoblesseOblige" }, name)).toContain("Noblesse Oblige");
    expect(problemText(en, { kind: "noWeapon", character: "Bennett" }, name)).toContain("Bennett");
  });
});

describe("names", () => {
  it("uses the official names, else gcsim's", () => {
    expect(reactionName(fr, "vaporize")).toBe("Évaporation");
    expect(reactionName(fr, "freeze")).toBe("Gel");
    expect(reactionName(en, "freeze")).toBe("Frozen");
    expect(reactionName(fr, "lunarcharged")).toBe("Sélénocution");
    expect(reactionName(fr, "something-new")).toBe("something-new");
    expect(elementName(fr, "physical")).toBe(fr.gc_physical);
    expect(auraName(fr, "frozen")).toBe("Gel");
    expect(auraName(fr, "hydro")).toBe(fr.ele_hydro);
  });
});

const team = (id: string, members: string[], dps: number, targets = 1): Ranked => ({
  team: members, entryId: id, description: "", submitter: "", created: 0, publishedDps: 0, variants: 1,
  dps, sd: 0, characterDps: {}, waits: {}, iterations: 30,
  profile: { reactions: {}, amplified: {}, elements: {}, auras: {} }, targets,
});

describe("abyssPairs", () => {
  it("pairs teams with no character in common, best weaker half first", () => {
    const pairs = abyssPairs([
      team("a", ["Furina", "Skirk"], 100),
      team("b", ["Mavuika", "Bennett"], 90),
      team("c", ["Furina", "Mavuika"], 95),
      team("d", ["Xiao", "Faruzan"], 80),
    ], 10);
    expect(pairs[0].a.entryId + pairs[0].b.entryId).toBe("ab");
    expect(pairs[0].weaker).toBe(90);
    expect(pairs.some((p) => [p.a.entryId, p.b.entryId].includes("c") && [p.a.entryId, p.b.entryId].includes("a"))).toBe(false);
  });
  it("counts every Traveler as one character, and ignores multi-target teams", () => {
    const pairs = abyssPairs([
      team("a", ["TravelerAnemo", "Bennett"], 100),
      team("b", ["TravelerGeo", "Xiao"], 90),
      team("c", ["Furina", "Skirk"], 80, 2),
    ], 10);
    expect(pairs).toHaveLength(0);
  });
});

describe("errorText network humanization", () => {
  it("translates raw DNS, rate-limit, and SHA-256 errors into readable messages", () => {
    expect(errorText(strings.en, { code: "other", message: "dns error: failed to lookup address for db.kqm.gg" }))
      .toContain("db.kqm.gg");
    expect(errorText(strings.fr, { code: "other", message: "http status: 429 rate limit exceeded" }))
      .toContain("GitHub");
    expect(errorText(strings.en, "downloaded file does not match gcsim v2.50.0 (size or SHA-256): removed"))
      .toContain("SHA-256");
    expect(errorText(strings.en, "custom local message")).toBe("custom local message");
  });
});

describe("startsFull", () => {
  it("a missing or empty startEnergy is a full start", () => {
    expect(startsFull({ assumptions: {} } as unknown as Ranked)).toBe(true);
    expect(startsFull({ assumptions: { startEnergy: {} } } as unknown as Ranked)).toBe(true);
    expect(startsFull({} as unknown as Ranked)).toBe(true);
  });
  it("any start_energy written by the author is not a full start", () => {
    expect(startsFull({ assumptions: { startEnergy: { Furina: 0 } } } as unknown as Ranked)).toBe(false);
  });
});
