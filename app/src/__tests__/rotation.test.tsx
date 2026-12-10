// @vitest-environment jsdom
// The Rotation tab: the fight gcsim played, shown as it was logged (nothing guessed).
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { RotationSample, SampleAction } from "../api";
import { fill, strings } from "../i18n";

const t = strings.fr;

const mocks = vi.hoisted(() => ({ sample: vi.fn() }));
vi.mock("../api", () => ({
  api: {
    gcsimRotationSample: (...a: unknown[]) => mocks.sample(...a),
    gcsimCancel: () => Promise.resolve(),
  },
}));

import { fieldTurns, RotationTab } from "../pages/gcsim/RotationTab";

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

beforeEach(() => mocks.sample.mockReset());
afterEach(cleanup);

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
});
