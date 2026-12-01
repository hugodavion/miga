import type { ReactNode } from "react";
import type { CmdError, Problem } from "./api";
import { fill, type Strings } from "./i18n";

export const Stars = ({ n }: { n: number | null }) =>
  n ? <span className={`stars r${n}`}>{"★".repeat(n)}</span> : <span className="muted">?</span>;

export const Dot = ({ element }: { element: string | null }) => <span className={`ele ele-${element ?? "none"}`} />;

/** A whole number in the UI language. Narrow no-break spaces (fr) become plain no-break
 *  spaces: the display font has no glyph for them. */
export const num = (n: number, lang: string) => Math.round(n).toLocaleString(lang).replace(/ /g, " ");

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

/** A command error in the player's language; unknown shapes are shown as they are. */
export function errorText(t: Strings, e: unknown, name: (k: string) => string = (k) => k): string {
  if (typeof e === "string") return e;
  const x = e as CmdError | null;
  switch (x?.code) {
    case "notInstalled": return t.err_notInstalled;
    case "noRotations": return t.err_noRotations;
    case "noAccount": return t.err_noAccount;
    case "cancelled": return t.err_cancelled;
    case "updatesNotConfigured": return t.err_updatesNotConfigured;
    case "notSimulable": return fill(t.err_notSimulable, { list: x.problems.map((p) => problemText(t, p, name)).join(" ; ") });
    case "gcsim": return fill(t.err_gcsim, { message: x.message });
    case "timeout": return fill(t.err_timeout, { s: x.seconds });
    case "incompatible": return fill(t.err_incompatible, { tag: x.tag, list: x.mismatches.join(" ; ") });
    case "other": return x.message;
    default: return String(e);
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
