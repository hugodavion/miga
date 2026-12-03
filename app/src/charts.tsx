// Small charts of gcsim measurements: plain HTML/CSS bars and one SVG ring, no chart
// library (the app stays light). Every chart only redraws values it is given, and
// prints each exact value next to its mark.

/** One measured value to draw. */
export interface BarRow { key: string; label: string; value: number; color?: string }

/** Horizontal bars from zero, longest first as given; the value is printed at the end. */
export function Bars({ rows, format, label }: { rows: BarRow[]; format: (v: number) => string; label?: string }) {
  const max = Math.max(...rows.map((r) => r.value), 0);
  if (max <= 0) return null;
  return (
    <ul className="ch-bars" aria-label={label}>
      {rows.map((r) => (
        <li key={r.key}>
          <span className="ch-label" title={r.label}>{r.label}</span>
          <span className="ch-track">
            <span className="ch-fill" style={{ width: `${(r.value / max) * 100}%`, background: r.color }} />
          </span>
          <span className="ch-value">{format(r.value)}</span>
        </li>
      ))}
    </ul>
  );
}

/** Shares of a whole (fractions summing to about 1) as a ring, with a legend. */
export function Ring({ parts, format, label }: { parts: BarRow[]; format: (v: number) => string; label?: string }) {
  const total = parts.reduce((s, p) => s + p.value, 0);
  if (total <= 0) return null;
  // Circumference 100 so dash lengths read as percentages of the ring.
  const r = 100 / (2 * Math.PI);
  let start = 0;
  return (
    <div className="ch-ring">
      <svg viewBox="0 0 42 42" role="img" aria-label={label}>
        <circle cx="21" cy="21" r={r} className="ch-ring-track" />
        {parts.map((p) => {
          const len = (p.value / total) * 100;
          const seg = (
            <circle key={p.key} cx="21" cy="21" r={r} fill="none" stroke={p.color} strokeWidth="6"
              strokeDasharray={`${len} ${100 - len}`} strokeDashoffset={25 - start}>
              <title>{`${p.label} ${format(p.value)}`}</title>
            </circle>
          );
          start += len;
          return seg;
        })}
      </svg>
      <ul className="ch-legend small">
        {parts.map((p) => (
          <li key={p.key}><span className="ch-swatch" style={{ background: p.color }} /> <strong>{format(p.value)}</strong> {p.label}</li>
        ))}
      </ul>
    </div>
  );
}

/** One measured change: its gain over the current build and the 95 % margin of that gain. */
export interface GainRow { key: string; label: string; gain: number; pm: number; note?: string }

/** Gains around a zero line (the current build). Each bar runs from zero to the gain;
 *  the whisker spans gain ± margin, so a whisker that crosses zero is no measurable
 *  difference. Same three kinds as the `Verdict` chips. */
export function GainChart({ rows, format, zeroLabel, marginText, label }: {
  rows: GainRow[]; format: (v: number) => string; zeroLabel: string;
  /** Words around the margin value ("margin ± x"): the bare ± sign was not understood. */
  marginText: (pm: string) => string; label?: string;
}) {
  const reach = Math.max(...rows.map((r) => Math.abs(r.gain) + r.pm), 0);
  if (reach <= 0) return null;
  // Percent position on a scale from -reach to +reach.
  const at = (v: number) => 50 + (v / reach) * 50;
  return (
    <figure className="ch-gains" aria-label={label}>
      <ul>
        {/* Same grid as the rows, so the label sits exactly over the zero line. */}
        <li className="ch-gains-head small muted" aria-hidden="true">
          <span /><span className="ch-gain-track"><span className="ch-zero-label">{zeroLabel}</span></span><span />
        </li>
        {rows.map((r) => {
          const kind = Math.abs(r.gain) <= r.pm ? "tie" : r.gain > 0 ? "gain" : "loss";
          const [a, b] = [at(Math.min(0, r.gain)), at(Math.max(0, r.gain))];
          return (
            <li key={r.key} className={kind}>
              <span className="ch-label" title={r.note}>{r.label}</span>
              <span className="ch-gain-track">
                <span className="ch-zero" />
                <span className="ch-gain-bar" style={{ left: `${a}%`, width: `${b - a}%` }} />
                <span className="ch-whisker" style={{ left: `${at(r.gain - r.pm)}%`, width: `${at(r.gain + r.pm) - at(r.gain - r.pm)}%` }} />
              </span>
              <span className="ch-value">{r.gain >= 0 ? "+" : "−"}{format(Math.abs(r.gain))} <span className="muted">{marginText(format(r.pm))}</span></span>
            </li>
          );
        })}
      </ul>
    </figure>
  );
}

/** Two measurements of the same things side by side (two teams). */
export interface TwinRow { key: string; label: string; a: number; b: number }

/** `legend`: false for a second chart under a first one that already names the two. */
export function TwinBars({ rows, format, names, legend = true }: { rows: TwinRow[]; format: (v: number) => string; names: [string, string]; legend?: boolean }) {
  const max = Math.max(...rows.flatMap((r) => [r.a, r.b]), 0);
  if (max <= 0) return null;
  return (
    <div className="ch-twins">
      {legend && (
        <div className="ch-legend small">
          <span><span className="ch-swatch a" /> {names[0]}</span>
          <span><span className="ch-swatch b" /> {names[1]}</span>
        </div>
      )}
      <ul>
        {rows.map((r) => (
          <li key={r.key}>
            <span className="ch-label" title={r.label}>{r.label}</span>
            <span className="ch-pair">
              <span className="ch-track"><span className="ch-fill a" style={{ width: `${(r.a / max) * 100}%` }} /></span>
              <span className="ch-track"><span className="ch-fill b" style={{ width: `${(r.b / max) * 100}%` }} /></span>
            </span>
            <span className="ch-value"><span>{format(r.a)}</span><span>{format(r.b)}</span></span>
          </li>
        ))}
      </ul>
    </div>
  );
}
