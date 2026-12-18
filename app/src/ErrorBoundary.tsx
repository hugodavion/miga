import { Component, type ErrorInfo, type ReactNode } from "react";
import { api } from "./api";
import { strings, type Lang } from "./i18n";

/** Catches a crash while drawing any screen and shows a message instead of a blank
 *  window. It sits above `App`, so it reads the language from storage, not from state. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    // The log is the only trace the player can send back; a failed write must not
    // raise a second error from inside the error screen.
    api.logUiError(`${error.message} | ${info.componentStack ?? ""}`).catch(() => {});
  }

  render() {
    if (!this.state.failed) return this.props.children;
    const t = strings[(localStorage.getItem("lang") as Lang) === "fr" ? "fr" : "en"];
    return (
      <div role="alert" style={{ padding: 32, maxWidth: 560, margin: "10vh auto", color: "var(--ink, #eee)" }}>
        <h1 style={{ fontSize: 20 }}>{t.crash_title}</h1>
        <p>{t.crash_text}</p>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn" onClick={() => window.location.reload()}>{t.crash_reload}</button>
          <button className="btn ghost" onClick={() => api.openLogFolder().catch(() => {})}>{t.crash_openLog}</button>
        </div>
      </div>
    );
  }
}
