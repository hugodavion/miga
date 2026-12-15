// @vitest-environment jsdom
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CharacterStats } from "../api";

/** One pending gcsim run the test ends by hand. */
interface Run { key: string; resolve: (s: CharacterStats) => void; reject: (e: unknown) => void }
const runs = vi.hoisted(() => ({ list: [] as unknown[] }));
vi.mock("../api", () => ({
  api: {
    gcsimCharacterStats: (key: string) => new Promise((resolve, reject) => { runs.list.push({ key, resolve, reject }); }),
  },
}));

import { forgetCharacterStats, getCachedCharacterStats, loadCharacterStats, useRosterStats } from "../char_stats";

const run = (i: number) => runs.list[i] as Run;
const asked = () => (runs.list as Run[]).map((r) => r.key);
const stats = (atk: number): CharacterStats => ({ stats: { atk }, simVersion: "v2.50.0" });
/** Lets the promise chains of the store settle. */
const settle = () => act(async () => { await new Promise((r) => setTimeout(r, 0)); });

beforeEach(() => { runs.list.length = 0; forgetCharacterStats(); });
afterEach(async () => {
  cleanup();
  // A run left open would hold back the next test's run of the same character.
  for (let i = 0; i < runs.list.length; i += 1) { run(i).resolve(stats(0)); await settle(); }
});

describe("gcsim stats of a character", () => {
  it("runs gcsim once when the sheet and the cards ask together, then answers from memory", async () => {
    const a = loadCharacterStats("Furina");
    const b = loadCharacterStats("Furina");
    await settle();
    expect(asked()).toEqual(["Furina"]);
    run(0).resolve(stats(1000));
    expect(await a).toEqual(stats(1000));
    expect(await b).toEqual(stats(1000));
    await loadCharacterStats("Furina");
    expect(asked()).toEqual(["Furina"]);
  });

  it("asks again after a failure", async () => {
    const a = loadCharacterStats("Furina");
    await settle();
    run(0).reject({ code: "other", message: "x" });
    await expect(a).rejects.toEqual({ code: "other", message: "x" });
    void loadCharacterStats("Furina");
    await settle();
    expect(asked()).toEqual(["Furina", "Furina"]);
  });

  it("never keeps the answer of a previous account, nor runs twice in the same gcsim folder", async () => {
    void loadCharacterStats("Furina");
    await settle();
    forgetCharacterStats();
    const fresh = loadCharacterStats("Furina");
    await settle();
    // The old run still writes its files: the new one waits for it.
    expect(asked()).toEqual(["Furina"]);
    run(0).resolve(stats(1));
    await settle();
    expect(getCachedCharacterStats("Furina")).toBeUndefined();
    expect(asked()).toEqual(["Furina", "Furina"]);
    run(1).resolve(stats(2));
    expect(await fresh).toEqual(stats(2));
    expect(getCachedCharacterStats("Furina")).toEqual(stats(2));
  });
});

describe("gcsim stats of the whole page", () => {
  const view = {};

  it("asks one character at a time and goes on after a failure", async () => {
    const { result } = renderHook(() => useRosterStats(["Furina", "Skirk"], view));
    await settle();
    expect(asked()).toEqual(["Furina"]);
    run(0).reject({ code: "gcsim", message: "x" });
    await waitFor(() => expect(asked()).toEqual(["Furina", "Skirk"]));
    run(1).resolve(stats(2000));
    await waitFor(() => expect(result.current.get("Skirk")).toEqual({ stats: stats(2000) }));
    expect(result.current.get("Furina")).toEqual({ error: { code: "gcsim", message: "x" } });
  });

  it("asks once when gcsim is not installed, and says so for everyone", async () => {
    const { result } = renderHook(() => useRosterStats(["Furina", "Skirk"], view));
    await settle();
    run(0).reject({ code: "notInstalled" });
    await waitFor(() => expect(result.current.size).toBe(2));
    expect(result.current.get("Skirk")).toEqual({ error: { code: "notInstalled" } });
    expect(asked()).toEqual(["Furina"]);
  });

  it("replaces a failure when the sheet gets the stats later", async () => {
    const { result } = renderHook(() => useRosterStats(["Furina"], view));
    await settle();
    run(0).reject({ code: "gcsim", message: "x" });
    await waitFor(() => expect(result.current.get("Furina")).toEqual({ error: { code: "gcsim", message: "x" } }));
    void loadCharacterStats("Furina");
    await settle();
    run(1).resolve(stats(3000));
    await waitFor(() => expect(result.current.get("Furina")).toEqual({ stats: stats(3000) }));
  });

  it("stops when the page closes", async () => {
    const { unmount } = renderHook(() => useRosterStats(["Furina", "Skirk"], view));
    await settle();
    unmount();
    run(0).resolve(stats(1));
    await settle();
    expect(asked()).toEqual(["Furina"]);
  });

  it("starts over with a new import, without the old answers", async () => {
    const { result, rerender } = renderHook(({ v }) => useRosterStats(["Furina"], v), { initialProps: { v: {} } });
    await settle();
    run(0).resolve(stats(1));
    await waitFor(() => expect(result.current.get("Furina")).toEqual({ stats: stats(1) }));
    forgetCharacterStats();
    rerender({ v: {} });
    expect(result.current.get("Furina")).toBeUndefined();
    await waitFor(() => expect(asked()).toEqual(["Furina", "Furina"]));
    run(1).resolve(stats(2));
    await waitFor(() => expect(result.current.get("Furina")).toEqual({ stats: stats(2) }));
  });
});
