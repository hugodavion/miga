// @vitest-environment jsdom
// The Rotation tab: the fight gcsim played, shown as it was logged (nothing guessed).
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { RotationSample, SampleAction } from "../api";
import { fill, strings } from "../i18n";

const t = strings.fr;

const mocks = vi.hoisted(() => ({ sample: vi.fn(), cancel: vi.fn() }));
vi.mock("../api", () => ({
  api: {
    gcsimRotationSample: (...a: unknown[]) => mocks.sample(...a),
    gcsimCancel: (...a: unknown[]) => { mocks.cancel(...a); return Promise.resolve(); },
  },
}));

import { fieldTurns, repeatBlocks, RotationTab } from "../pages/gcsim/RotationTab";

const act = (character: string, action: string, at: number, params: string[] = []): SampleAction => ({ character, action, params, at });
const SAMPLE: RotationSample = {
  seed: "42", simVersion: "v2.50.0", duration: 100,
  actions: [
    act("Escoffier", "skill", 0), act("Escoffier", "attack", 0.5), act("Escoffier", "attack", 1),
    act("Furina", "skill", 2.7, ["hold=1"]), act("Furina", "waveride", 3),
    act("Skirk", "burst", 40),
  ],
};
const name = (k: string) => k;
const mount = (over: Partial<Parameters<typeof RotationTab>[0]> = {}) =>
  render(<RotationTab t={t} entryId="e1" potential={false} author={false} name={name} {...over} />);

beforeEach(() => { mocks.sample.mockReset(); mocks.cancel.mockReset(); });
afterEach(cleanup);

describe("a team optimised again", () => {
  it("drops the fight of the old build and reads again what is kept for the new one", async () => {
    mocks.sample.mockResolvedValueOnce(SAMPLE).mockResolvedValue(null);
    const el = (builtAt: number) => <RotationTab t={t} entryId="e1" potential author={false} name={name} builtAt={builtAt} />;
    const { rerender } = render(el(10));
    await waitFor(() => expect(document.body.textContent).toContain("Escoffier"));
    rerender(el(20));
    await waitFor(() => expect(mocks.sample).toHaveBeenCalledTimes(2));
    expect(mocks.sample).toHaveBeenLastCalledWith("e1", true, false, false);
    await waitFor(() => expect(document.body.textContent).not.toContain("Escoffier"));
  });
});

describe("fieldTurns", () => {
  it("groups by character and counts repeats", () => {
    expect(fieldTurns([act("Furina", "attack", 0), act("Furina", "attack", 0.5), act("Furina", "skill", 1), act("Skirk", "skill", 2)]))
      .toEqual([
        { character: "Furina", at: 0, acts: [{ action: "attack", params: [], count: 2 }, { action: "skill", params: [], count: 1 }] },
        { character: "Skirk", at: 2, acts: [{ action: "skill", params: [], count: 1 }] },
      ]);
  });
  it("keeps different params apart", () => {
    const turns = fieldTurns([act("Kazuha", "skill", 0, ["hold=1"]), act("Kazuha", "skill", 1)]);
    expect(turns[0].acts).toEqual([
      { action: "skill", params: ["hold=1"], count: 1 },
      { action: "skill", params: [], count: 1 },
    ]);
  });
});

describe("repeatBlocks", () => {
  // Turns A, B repeated three times at different instants, then C.
  const seq = [
    act("Skirk", "skill", 5, ["hold=1"]), act("Furina", "burst", 7),
    act("Skirk", "skill", 20, ["hold=1"]), act("Furina", "burst", 22),
    act("Skirk", "skill", 35, ["hold=1"]), act("Furina", "burst", 37),
    act("Neuvillette", "charge", 50),
  ];

  it("shows exactly repeated turns once, with how many times and when", () => {
    const blocks = repeatBlocks(fieldTurns(seq), 60);
    expect(blocks.map((b) => [b.turns.map((x) => x.character), b.times, b.from, b.until])).toEqual([
      [["Skirk", "Furina"], 3, 5, 50],
      [["Neuvillette"], 1, 50, 60],
    ]);
  });

  it("does not group turns whose params differ", () => {
    const blocks = repeatBlocks(fieldTurns([
      act("Skirk", "skill", 0, ["hold=1"]), act("Furina", "burst", 1),
      act("Skirk", "skill", 2), act("Furina", "burst", 3),
    ]), 4);
    expect(blocks.every((b) => b.times === 1)).toBe(true);
    expect(blocks.length).toBe(4);
  });

  it("does not group turns whose counts differ", () => {
    const blocks = repeatBlocks(fieldTurns([
      act("Furina", "attack", 0), act("Skirk", "burst", 1),
      act("Furina", "attack", 2), act("Furina", "attack", 2.5), act("Skirk", "burst", 3),
    ]), 4);
    expect(blocks.every((b) => b.times === 1)).toBe(true);
  });
});

describe("Rotation tab", () => {
  it("loads the kept sample without running gcsim", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    mount();
    await waitFor(() => expect(screen.getByText(/v2\.50\.0/)).toBeTruthy());
    expect(mocks.sample).toHaveBeenCalledWith("e1", false, false, false);
    expect(document.body.textContent).toContain("42"); // the seed
  });

  it("runs gcsim only on demand", async () => {
    mocks.sample.mockImplementation((_e, _p, _a, run: boolean) => Promise.resolve(run ? SAMPLE : null));
    mount();
    const button = await screen.findByText(t.gc_rotRun);
    expect(mocks.sample).toHaveBeenCalledTimes(1);
    fireEvent.click(button);
    await waitFor(() => expect(document.querySelectorAll(".rot-turn").length).toBe(3));
    expect(mocks.sample).toHaveBeenLastCalledWith("e1", false, false, true);
  });

  it("stops a running fight without stopping the other calculations", async () => {
    // The fight never ends on its own: only the Cancel button can stop it.
    mocks.sample.mockImplementation((_e, _p, _a, run: boolean) => (run ? new Promise(() => {}) : Promise.resolve(null)));
    mount();
    fireEvent.click(await screen.findByText(t.gc_rotRun));
    fireEvent.click(await screen.findByText(t.gc_cancel));
    expect(mocks.cancel).toHaveBeenCalledWith("rotation");
  });

  it("shows an unknown action verbatim, and params with their help", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    mount();
    await waitFor(() => expect(document.querySelectorAll(".rot-turn").length).toBe(3));
    expect(screen.getByText("waveride")).toBeTruthy();
    const p = screen.getByText("hold=1");
    expect(p.getAttribute("title")).toBe(t.gc_rotParamHelp);
  });

  it("shows the start energy the author wrote, or the default", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    const { unmount } = mount({ startEnergy: { Furina: 0 } });
    await waitFor(() => expect(screen.getByText(fill(t.gc_startEnergyZero, { names: "Furina 0" }))).toBeTruthy());
    unmount();
    mount();
    await waitFor(() => expect(screen.getByText(t.gc_startEnergyFull)).toBeTruthy());
  });

  it("labels the build: the author's before Optimiser", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    mount({ potential: true, author: true });
    await waitFor(() => expect(document.body.textContent).toContain(t.gc_rotBuildAuthor));
    expect(mocks.sample).toHaveBeenCalledWith("e1", true, true, false);
  });

  it("shows 30 s of the timeline, and the slider moves the window", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    mount();
    await waitFor(() => expect(screen.getByTestId("rot-window").textContent).toBe(fill(t.gc_rotWindow, { from: 0, to: 30 })));
    fireEvent.change(screen.getByRole("slider"), { target: { value: "30" } });
    expect(screen.getByTestId("rot-window").textContent).toBe(fill(t.gc_rotWindow, { from: 30, to: 60 }));
  });

  it("shows an error and keeps the button usable", async () => {
    mocks.sample.mockImplementation((_e, _p, _a, run: boolean) => (run ? Promise.reject({ code: "gcsim", message: "boom" }) : Promise.resolve(null)));
    mount();
    const button = await screen.findByText(t.gc_rotRun);
    fireEvent.click(button);
    await waitFor(() => expect(document.querySelector(".rot-error")).toBeTruthy());
    expect((screen.getByText(t.gc_rotRun) as HTMLButtonElement).disabled).toBe(false);
  });

  it("shows the author's KQM description as is", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    mount({ description: "Skirk hE Q twice" });
    await waitFor(() => expect(screen.getByText("Skirk hE Q twice")).toBeTruthy());
    expect(screen.getByText(t.gc_rotAuthorDesc)).toBeTruthy();
  });

  it("shows each member's share of the measured damage, largest first", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    mount({ characterDps: { Furina: 160, Skirk: 330, Escoffier: 180, Neuvillette: 330 }, fights: 1000, shareBuild: "build publié" });
    await waitFor(() => expect(document.querySelectorAll(".rot-share-row").length).toBe(4));
    const rows = Array.from(document.querySelectorAll(".rot-share-row")).map((e) => e.textContent ?? "");
    expect(rows[0]).toMatch(/33\s%/);
    expect(rows[3]).toContain("Furina");
    expect(rows[3]).toMatch(/16\s%/);
    // Compared as text: getByText would normalise the narrow no-break space of "1 000" on one side only.
    expect(document.querySelector(".rot h4")?.textContent).toBe(fill(t.gc_rotShare, { n: (1000).toLocaleString("fr"), build: "build publié" }));
  });

  it("frames exactly repeated turns once with how many times", async () => {
    const loop = [0, 10, 20].flatMap((t0) => [act("Skirk", "skill", t0, ["hold=1"]), act("Furina", "burst", t0 + 2)]);
    mocks.sample.mockResolvedValue({ ...SAMPLE, duration: 40, actions: [...loop, act("Escoffier", "skill", 30)] });
    mount();
    await waitFor(() => expect(document.querySelector(".rot-repeat")).toBeTruthy());
    expect(document.querySelectorAll(".rot-repeat .rot-turn").length).toBe(2);
    expect(screen.getByText(fill(t.gc_rotRepeat, { n: 2 }))).toBeTruthy();
    expect(screen.getByText(fill(t.gc_rotRepeatTimes, { times: 3, from: "0,0", to: "30,0" }))).toBeTruthy();
  });

  it("a fight run for one team never shows under another picked meanwhile", async () => {
    let finish!: (s: RotationSample) => void;
    mocks.sample.mockImplementation((_id: string, _p: boolean, _a: boolean, run: boolean) =>
      run ? new Promise<RotationSample>((r) => { finish = r; }) : Promise.resolve(null));
    const { rerender } = mount();
    fireEvent.click(await screen.findByText(t.gc_rotRun));
    rerender(<RotationTab t={t} entryId="e2" potential={false} author={false} name={name} />);
    await waitFor(() => expect((screen.getByText(t.gc_rotRun) as HTMLButtonElement).disabled).toBe(false));
    finish(SAMPLE);
    await new Promise((r) => setTimeout(r, 0));
    expect(document.querySelector(".rot-seq")).toBeNull();
  });

  it("draws an action that falls exactly on the end of the window", async () => {
    mocks.sample.mockResolvedValue({ ...SAMPLE, duration: 30, actions: [act("Skirk", "skill", 0), act("Furina", "burst", 30)] });
    mount();
    await waitFor(() => expect(document.querySelectorAll(".rot-mark").length).toBe(2));
  });

  it("puts the timeline above the sequence", async () => {
    mocks.sample.mockResolvedValue(SAMPLE);
    mount();
    await waitFor(() => expect(document.querySelector(".rot-seq")).toBeTruthy());
    const svg = document.querySelector(".rot-svg")!, seq = document.querySelector(".rot-seq")!;
    expect(svg.compareDocumentPosition(seq) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
