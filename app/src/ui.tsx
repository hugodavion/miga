import type { ReactNode } from "react";
import type { CmdError, NotOptimizable, Problem } from "./api";
import { fill, type Strings } from "./i18n";

export const Stars = ({ n }: { n: number | null }) =>
  n ? <span className={`stars r${n}`}>{"★".repeat(n)}</span> : <span className="muted">?</span>;

const ELE_PATHS: Record<string, string> = {
  // Pyro: stylized flame
  pyro: "M12 2C9.5 6 7 8.5 7 13a5 5 0 0 0 10 0c0-3-1.6-5.2-2.8-6.8-.3 1.4-1.2 2.4-2.2 2.6.5-2.1.6-4.5 0-6.8Z",
  // Hydro: crisp water droplet with inner wave
  hydro: "M12 2.5C8 8 6 11 6 14.5a6 6 0 0 0 12 0C18 11 16 8 12 2.5Zm0 15.5a3.5 3.5 0 0 1-3.5-3.5c0-.6.1-1.2.4-1.7.7 1.3 2 2.2 3.6 2.2 1.1 0 2.1-.4 2.9-1.1A3.5 3.5 0 0 1 12 18Z",
  // Anemo: stylized wind swirl
  anemo: "M4 11h10.5a2.5 2.5 0 1 0-2.3-3.5M3 15h14a2.5 2.5 0 1 1-2.2 3.6M6 7h5.5a2 2 0 1 0-1.8-2.8",
  // Electro: sharp lightning crest
  electro: "M13.5 2 5 13h6l-1.5 9L19 10.5h-6L13.5 2Z",
  // Dendro: heart-shaped leaf with stem
  dendro: "M12 3C7 5.5 4.5 9.5 5.5 14c.8 3.2 3.5 5 6.5 5s5.7-1.8 6.5-5C19.5 9.5 17 5.5 12 3Zm0 4v11m0-6-3-2m3 4 3-2",
  // Cryo: 6-point snowflake crystal
  cryo: "M12 2v20M4.5 6.5l15 11M19.5 6.5l-15 11M9.5 4.5 12 7l2.5-2.5M9.5 19.5 12 17l2.5 2.5",
  // Geo: faceted diamond crystal
  geo: "M12 2 4.5 9.5 12 22l7.5-12.5L12 2Zm0 4.5 3.8 3.8L12 17.5 8.2 10.3 12 6.5Z",
};

export const Dot = ({ element }: { element: string | null }) => {
  const path = element ? ELE_PATHS[element] : undefined;
  if (!path) return <span className="ele ele-none" />;
  const strokeOnly = element === "anemo" || element === "cryo";
  return (
    <svg className={`ele-svg txt-${element}`} viewBox="0 0 24 24" aria-hidden="true"
      fill={strokeOnly ? "none" : "currentColor"} stroke="currentColor"
      strokeWidth={strokeOnly ? 2.1 : 0.6} strokeLinecap="round" strokeLinejoin="round">
      <path d={path} />
    </svg>
  );
};

/** A whole number in the UI language. Narrow no-break spaces (fr) become plain no-break
 *  spaces: the display font has no glyph for them. */
export const num = (n: number, lang: string) => Math.round(n).toLocaleString(lang).replace(/ /g, " ");

/** In a narrow window the top menu scrolls sideways: bring the open tab fully into view,
 *  so its label is not the one that stays cut ("MES PERSON…"). */
export function revealCurrentTab(nav: HTMLElement | null): void {
  nav?.querySelector<HTMLElement>('[aria-current="page"]')?.scrollIntoView?.({ inline: "nearest", block: "nearest" });
}

/** A team in a menu: the number and the role come first, the members last. A native menu
 *  cuts a long option at its end, and the cut must fall on the last member's name, not on
 *  the DPS the player is comparing. */
export function teamOptionLabel(team: string[], dps: number, role: string | null, name: (k: string) => string, lang: string): string {
  return `${num(dps, lang)} DPS${role ? ` · ${role}` : ""} — ${team.map(name).join(" · ")}`;
}

export function problemText(t: Strings, p: Problem, name: (k: string) => string): string {
  switch (p.kind) {
    case "notOwned": return fill(t.err_notOwned, { name: name(p.character) });
    case "characterUnknown": return fill(t.err_characterUnknown, { name: name(p.character) });
    case "noWeapon": return fill(t.err_noWeapon, { name: name(p.character) });
    case "weaponUnknown": return fill(t.err_weaponUnknown, { name: name(p.character), item: name(p.weapon) });
    case "setUnknown": return fill(t.err_setUnknown, { name: name(p.character), item: name(p.set) });
    case "statUnknown": return fill(t.err_statUnknown, { name: name(p.character), item: p.stat });
    case "action": return fill(t.err_action, { name: name(p.character), item: p.action });
  }
}

/** Translates raw HTTP/DNS/transport errors into clear human-readable guidance
 *  while keeping local non-network error messages intact. */
function humanizeMessage(t: Strings, msg: string): string {
  const low = msg.toLowerCase();
  if (low.includes("does not match gcsim") && low.includes("sha-256")) {
    return t.err_netChecksum;
  }
  if (low.includes("rate limit") || low.includes("status: 429") || (low.includes("github") && low.includes("status: 403"))) {
    return t.err_netRateLimit;
  }
  const isNetwork =
    low.includes("dns") ||
    low.includes("failed to lookup") ||
    low.includes("no such host") ||
    low.includes("network is unreachable") ||
    low.includes("connection refused") ||
    low.includes("connection reset") ||
    low.includes("timed out") ||
    low.includes("error sending request") ||
    low.includes("http status: 50") ||
    low.includes("http status: 52") ||
    low.includes("transport");
  if (isNetwork) {
    const service = low.includes("kqm") ? "db.kqm.gg" : low.includes("github") ? "GitHub" : "GitHub / db.kqm.gg";
    return fill(t.err_netOffline, { service });
  }
  return msg;
}

/** A command error in the player's language; unknown shapes are shown as they are. */
/** Why a team cannot be optimised, in the player's language. */
export function notOptimizableText(t: Strings, r: NotOptimizable, name: (k: string) => string): string {
  switch (r.kind) {
    case "noRequiredWeapon": return fill(t.gc_notOptNoWeapon, { needle: r.needle, who: name(r.character) });
    case "notEnoughArtifacts": return fill(t.gc_notOptNoArtifacts, { who: name(r.character) });
    case "noBuild": return fill(t.gc_notOptNoBuild, { who: name(r.character) });
  }
}

export function errorText(t: Strings, e: unknown, name: (k: string) => string = (k) => k): string {
  if (typeof e === "string") return humanizeMessage(t, e);
  const x = e as CmdError | null;
  switch (x?.code) {
    case "notInstalled": return t.err_notInstalled;
    case "noRotations": return t.err_noRotations;
    case "noAccount": return t.err_noAccount;
    case "cancelled": return t.err_cancelled;
    case "notOptimized": return t.err_notOptimized;
    case "notOptimizable": return notOptimizableText(t, x.reason, name);
    case "updatesNotConfigured": return t.err_updatesNotConfigured;
    case "notSimulable": return fill(t.err_notSimulable, { list: x.problems.map((p) => problemText(t, p, name)).join(" ; ") });
    case "gcsim": return fill(t.err_gcsim, { message: x.message });
    case "timeout": return fill(t.err_timeout, { s: x.seconds });
    case "incompatible": return fill(t.err_incompatible, { tag: x.tag, list: x.mismatches.join(" ; ") });
    case "other": return humanizeMessage(t, x.message);
    default: return humanizeMessage(t, String(e));
  }
}

/** One step of the setup path; `now` puts the step to do next forward. */
export function Step({ n, done, now, title, text, action }: { n: number; done: boolean; now?: boolean; title: string; text: string; action?: ReactNode }) {
  return (
    <div className={`gc-step ${done ? "done" : ""} ${now ? "now" : ""}`} aria-current={now ? "step" : undefined}>
      <span className="gc-step-n">{done ? "✓" : n}</span>
      <div className="gc-step-body">
        <strong>{title}</strong>
        <p className="small muted">{text}</p>
      </div>
      {action}
    </div>
  );
}

/** Arrow keys move the focus between the `selector` buttons inside the element
 *  (Up and Down to the nearest item of the row above or below, so grids work too;
 *  Home and End to the first and last). Enter opens, as on any button. */
export function onArrows(e: React.KeyboardEvent<HTMLElement>, selector: string) {
  const items = [...e.currentTarget.querySelectorAll<HTMLElement>(selector)];
  const i = items.indexOf(document.activeElement as HTMLElement);
  if (i < 0) return;
  let j: number;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    const r = items[i].getBoundingClientRect();
    const down = e.key === "ArrowDown";
    const boxes = items.map((el, k) => ({ k, b: el.getBoundingClientRect() }))
      .filter(({ b }) => (down ? b.top > r.top + 1 : b.top < r.top - 1));
    if (!boxes.length) return;
    const row = down ? Math.min(...boxes.map((x) => x.b.top)) : Math.max(...boxes.map((x) => x.b.top));
    j = boxes.filter((x) => Math.abs(x.b.top - row) < 2)
      .sort((a, b) => Math.abs(a.b.left - r.left) - Math.abs(b.b.left - r.left))[0].k;
  } else if (e.key === "ArrowRight") j = Math.min(i + 1, items.length - 1);
  else if (e.key === "ArrowLeft") j = Math.max(i - 1, 0);
  else if (e.key === "Home") j = 0;
  else if (e.key === "End") j = items.length - 1;
  else return;
  e.preventDefault();
  items[j].focus();
}

/** The same "loading" line everywhere something is read or computed. */
export const Loading = ({ text }: { text: string }) => <p className="small muted loading" role="status">{text}</p>;

/** 95 % margin of a mean measured over `n` fights with standard deviation `sd`. */
export const margin = (sd: number, n: number) => (1.96 * sd) / Math.sqrt(Math.max(n, 1));

/** "margin ± x", explained on hover. */
export const Margin = ({ t, lang, pm, it }: { t: Strings; lang: string; pm: number; it: number }) => (
  <span className="margin" title={fill(t.margin_help, { it: num(it, lang) })}>{fill(t.margin, { pm: num(pm, lang) })}</span>
);

/** Measured gain, no measurable difference, or measured loss: decided by the margin. */
export const Verdict = ({ t, gain, pm }: { t: Strings; gain: number; pm: number }) => {
  const kind = Math.abs(gain) <= pm ? "tie" : gain > 0 ? "gain" : "loss";
  return <span className={`verdict ${kind}`}>{t[`vd_${kind}` as const]}</span>;
};
