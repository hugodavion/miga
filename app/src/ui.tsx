export const Stars = ({ n }: { n: number | null }) =>
  n ? <span className={`stars r${n}`}>{"★".repeat(n)}</span> : <span className="muted">?</span>;

export const Dot = ({ element }: { element: string | null }) => <span className={`ele ele-${element ?? "none"}`} />;

/** A whole number in the UI language. Narrow no-break spaces (fr) become plain no-break
 *  spaces: the display font has no glyph for them. */
export const num = (n: number, lang: string) => Math.round(n).toLocaleString(lang).replace(/ /g, " ");
