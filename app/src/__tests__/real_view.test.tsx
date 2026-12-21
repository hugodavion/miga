// @vitest-environment jsdom
// The screens on what the Rust side really sends. `fixtures/view-beginner.json` is a
// snapshot of the backend's view of the synthetic beginner export, and a Rust test
// keeps it equal to the real output: so a view that changes shape cannot slip past
// the screens (see `the_view_matches_the_snapshot_the_screens_are_tested_on`).
import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ImportView } from "../api";
import { strings } from "../i18n";
import snapshot from "./fixtures/view-beginner.json";

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../api", () => ({
  api: {
    gcsimAbsences: () => Promise.resolve(null),
    gcsimAnalysis: () => Promise.resolve(null),
    gcsimCharacterStats: () => new Promise(() => {}),
  },
}));

import { Roster } from "../pages/Roster";

afterEach(cleanup);

// Every top-level field the screens read: listing them as a `Record` makes the
// compiler flag a field added to or removed from `ImportView` here.
const FIELDS: Record<keyof ImportView, true> = {
  source: true, summary: true, warnings: true, audit: true, builds: true, gcsimGaps: true,
  gcsimVersion: true, actions: true, extras: true, names: true, data: true,
};

describe("the real view of the beginner export", () => {
  it("has exactly the fields the interface declares", () => {
    expect(Object.keys(snapshot).sort()).toEqual(Object.keys(FIELDS).sort());
  });

  it("is drawn by the roster: every character of the export, with its name", async () => {
    const view = snapshot as unknown as ImportView;
    render(<Roster t={strings.fr} lang="fr" view={view} selected={null} setSelected={() => {}}
      nav={{ go: () => {}, openCharacter: () => {}, openTeams: () => {} }} />);
    await waitFor(() => expect(document.querySelectorAll(".char-card").length).toBe(view.audit.characters.length));
    for (const c of view.audit.characters) expect(document.body.textContent).toContain(view.names[c.key] ?? c.name);
  });
});
