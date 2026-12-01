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
