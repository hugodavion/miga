// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("../api", () => ({
  api: {
    about: () => Promise.resolve({ app: "0.1.11", gcsimTag: "v2.52.1", gcsimCommit: "f562f01b", data: { gameVersion: "7.2", source: { name: "GO", commit: "abcdef0", license: "MIT" } } }),
    gcsimStatus: () => Promise.resolve({ installed: true, tag: "v2.52.1", pinnedTag: "v2.52.1", size: 1, cached: 10, fetchedAt: 0, durationsKnown: true }),
    diagnosticExtra: () => Promise.resolve({ os: "macos", arch: "aarch64", log: [] }),
    // One unreadable ranking must not lose the rest.
    gcsimAnalysis: () => Promise.reject(new Error("unreadable")),
  },
}));

import { About } from "../About";
import { strings } from "../i18n";

const t = strings.en;
const setClipboard = (value: unknown) => Object.defineProperty(navigator, "clipboard", { value, configurable: true });
afterEach(() => { cleanup(); setClipboard(undefined); });

describe("Copy diagnostics", () => {
  it("writes to the clipboard during the click itself (WebKit refuses it later)", async () => {
    const writeText = vi.fn((_: string) => Promise.resolve());
    setClipboard({ writeText });
    render(<About t={t} lang="en" onClose={() => {}} />);
    const button = await screen.findByText(t.ab_copyDiag);
    await new Promise((r) => setTimeout(r, 0));
    fireEvent.click(button);
    expect(writeText).toHaveBeenCalledTimes(1); // no await in between
    expect(writeText.mock.calls[0][0]).toContain("(macos aarch64)");
    expect(writeText.mock.calls[0][0]).toContain("Current ranking: none saved");
    await waitFor(() => expect(screen.getByText(t.ab_copiedDiag)).toBeTruthy());
  });

  it("does not claim a copy when there is no clipboard", async () => {
    setClipboard(undefined);
    render(<About t={t} lang="en" onClose={() => {}} />);
    fireEvent.click(await screen.findByText(t.ab_copyDiag));
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.queryByText(t.ab_copiedDiag)).toBeNull();
  });
});
