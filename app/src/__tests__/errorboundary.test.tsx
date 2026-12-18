// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { strings } from "../i18n";

const mock = vi.hoisted(() => ({ opened: 0, logged: [] as string[] }));
vi.mock("../api", () => ({
  api: {
    openLogFolder: () => { mock.opened += 1; return Promise.resolve(); },
    logUiError: (detail: string) => { mock.logged.push(detail); return Promise.resolve(); },
  },
}));

import { ErrorBoundary } from "../ErrorBoundary";

function Broken(): never {
  throw new Error("render exploded");
}

afterEach(() => { cleanup(); localStorage.clear(); mock.opened = 0; mock.logged = []; });

describe("ErrorBoundary", () => {
  it("replaces a crashed screen with a message, logs the error and links the log folder", () => {
    // React prints the caught error to the console; keep the test output clean.
    vi.spyOn(console, "error").mockImplementation(() => {});
    localStorage.setItem("lang", "fr");
    render(<ErrorBoundary><Broken /></ErrorBoundary>);
    expect(screen.getByText(strings.fr.crash_title)).toBeTruthy();
    expect(mock.logged.some((d) => d.includes("render exploded"))).toBe(true);
    fireEvent.click(screen.getByText(strings.fr.crash_openLog));
    expect(mock.opened).toBe(1);
  });

  it("shows the English text when the app language is English", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    render(<ErrorBoundary><Broken /></ErrorBoundary>);
    expect(screen.getByText(strings.en.crash_title)).toBeTruthy();
  });

  it("renders its children when nothing fails", () => {
    render(<ErrorBoundary><p>fine</p></ErrorBoundary>);
    expect(screen.getByText("fine")).toBeTruthy();
  });
});
