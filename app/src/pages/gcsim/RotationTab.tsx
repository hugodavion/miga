// The Rotation tab: ONE fight gcsim played with the team's rotation, shown as logged
// (who took the field when, which actions, with gcsim's own parameters). Nothing is
// read from the rotation script and nothing is interpreted: no "opening", no "loop".
import { useEffect, useState } from "react";
import { api, type RotationSample, type SampleAction } from "../../api";
import { fill, type Strings } from "../../i18n";
import { errorText } from "../../ui";

/** One action of a field turn; equal consecutive actions (same params) are counted. */
export interface TurnAction { action: string; params: string[]; count: number }
/** A stretch where one character is on the field. */
export interface Turn { character: string; at: number; acts: TurnAction[] }

/** Groups the logged actions into field turns: a new turn starts when the character
 *  changes. Counting repeats is arithmetic, not interpretation. */
export function fieldTurns(actions: SampleAction[]): Turn[] {
  const turns: Turn[] = [];
  for (const a of actions) {
    let turn = turns[turns.length - 1];
    if (!turn || turn.character !== a.character) {
      turn = { character: a.character, at: a.at, acts: [] };
      turns.push(turn);
    }
    const last = turn.acts[turn.acts.length - 1];
    if (last && last.action === a.action && last.params.join(",") === a.params.join(",")) last.count += 1;
    else turn.acts.push({ action: a.action, params: a.params, count: 1 });
  }
  return turns;
}

/** Seconds shown at once on the timeline; the slider moves this window. */
const WINDOW = 30;
const STEP = 5;
const LANE_H = 26;
const LABEL_W = 84;
const WIDTH = 640;

/** Label of a gcsim action; an action without a label is shown as gcsim wrote it. */
const actionLabel = (t: Strings, a: string) => (t as Record<string, string>)[`gc_act_${a}`] ?? a;

export function RotationTab({ t, lang = "fr", entryId, potential, author, startEnergy, name }: {
  t: Strings; lang?: string; entryId: string; potential: boolean;
  /** Potential before "Optimiser": the published build as the author wrote it. */
  author: boolean;
  startEnergy?: Record<string, number>;
  name: (k: string) => string;
}) {
  // undefined = still reading what was kept, null = nothing kept yet.
  const [sample, setSample] = useState<RotationSample | null | undefined>(undefined);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [from, setFrom] = useState(0);

  useEffect(() => {
    let live = true;
    setSample(undefined); setError(null); setFrom(0);
    api.gcsimRotationSample(entryId, potential, author, false)
      .then((s) => live && setSample(s))
      .catch((e) => { if (live) { setSample(null); setError(errorText(t, e, name)); } });
    return () => { live = false; };
  }, [entryId, potential, author]); // eslint-disable-line react-hooks/exhaustive-deps

  const run = () => {
    setRunning(true); setError(null);
    api.gcsimRotationSample(entryId, potential, author, true)
      .then(setSample)
      .catch((e) => setError(errorText(t, e, name)))
      .finally(() => setRunning(false));
  };

  const sec = (s: number) => s.toLocaleString(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const energy = startEnergy && Object.keys(startEnergy).length > 0
    ? fill(t.gc_startEnergyZero, { names: Object.entries(startEnergy).map(([k, v]) => `${name(k)} ${v}`).join(", ") })
    : t.gc_startEnergyFull;
  const build = author ? t.gc_rotBuildAuthor : potential ? t.gc_rotBuildOptimised : t.gc_rotBuildYours;

  return (
    <section className="rot">
      <p className="small muted">{t.gc_rotStart} <span>{energy}</span>.</p>
      {error && <p className="small warn rot-error">{error}</p>}
      {sample === undefined && <p className="muted">…</p>}
      {sample === null && (
        <button className="btn" disabled={running} onClick={run}>{running ? t.gc_running : t.gc_rotRun}</button>
      )}
      {sample && <Played t={t} sample={sample} header={fill(t.gc_rotHeader, { version: sample.simVersion, seed: sample.seed, build })}
        from={from} setFrom={setFrom} sec={sec} name={name} lang={lang} />}
    </section>
  );
}

function Played({ t, sample, header, from, setFrom, sec, name, lang }: {
  t: Strings; sample: RotationSample; header: string; from: number; setFrom: (n: number) => void;
  sec: (s: number) => string; name: (k: string) => string; lang: string;
}) {
  const turns = fieldTurns(sample.actions);
  // Lanes in order of first appearance on the field (as logged).
  const lanes = [...new Set(sample.actions.map((a) => a.character))];
  const maxFrom = Math.max(0, Math.ceil((sample.duration - WINDOW) / STEP) * STEP);
  const x = (at: number) => LABEL_W + ((at - from) / WINDOW) * (WIDTH - LABEL_W - 10);
  const inWindow = sample.actions.filter((a) => a.at >= from && a.at < from + WINDOW);
  const height = lanes.length * LANE_H + 22;
  return (
    <>
      <p className="small">{header}</p>
      <div className="rot-seq">
        {turns.map((turn, i) => (
          <div key={i} className="rot-turn">
            <span className="rot-at muted">{sec(turn.at)} s</span>
            <strong>{name(turn.character)}</strong>
            <span className="rot-acts">
              {turn.acts.map((a, j) => (
                <span key={j} className={`rot-pill ${a.action}`}>
                  <span>{actionLabel(t, a.action)}{a.count > 1 ? ` ×${a.count}` : ""}</span>
                  {a.params.map((p) => <span key={p} className="rot-param" title={t.gc_rotParamHelp}>{p}</span>)}
                </span>
              ))}
            </span>
          </div>
        ))}
      </div>
      <h4>{t.gc_rotTimeline}</h4>
      {maxFrom > 0 && (
        <input type="range" min={0} max={maxFrom} step={STEP} value={from} aria-label={t.gc_rotTimeline}
          onChange={(e) => setFrom(Number(e.target.value))} />
      )}
      <div data-testid="rot-window" className="small muted">{fill(t.gc_rotWindow, { from, to: Math.min(from + WINDOW, Math.ceil(sample.duration)) })}</div>
      <svg className="rot-svg" viewBox={`0 0 ${WIDTH} ${height}`} role="img" aria-label={t.gc_rotTimeline}>
        {lanes.map((c, i) => (
          <g key={c}>
            <text x={0} y={i * LANE_H + LANE_H / 2 + 4} className="rot-lane">{name(c)}</text>
            <line x1={LABEL_W} x2={WIDTH - 10} y1={i * LANE_H + LANE_H / 2} y2={i * LANE_H + LANE_H / 2} className="rot-axis" />
          </g>
        ))}
        {inWindow.map((a, k) => {
          const y = lanes.indexOf(a.character) * LANE_H + LANE_H / 2;
          const label = `${name(a.character)} · ${actionLabel(t, a.action)}${a.params.length ? ` ${a.params.join(",")}` : ""} · ${sec(a.at)} s`;
          const big = a.action === "skill" || a.action === "burst";
          return big ? (
            <g key={k} className={`rot-mark ${a.action}`}>
              <title>{label}</title>
              <rect x={x(a.at) - 7} y={y - 8} width={14} height={16} rx={3} />
              <text x={x(a.at)} y={y + 4} textAnchor="middle">{actionLabel(t, a.action)}</text>
            </g>
          ) : (
            <g key={k} className={`rot-mark ${a.action}`}>
              <title>{label}</title>
              <rect x={x(a.at) - 1.5} y={y - (a.action === "charge" ? 7 : 4)} width={3} height={a.action === "charge" ? 14 : 8} />
            </g>
          );
        })}
        {Array.from({ length: WINDOW / STEP + 1 }, (_, i) => from + i * STEP).map((s) => (
          <text key={s} x={x(s)} y={height - 4} textAnchor="middle" className="rot-tick">{s.toLocaleString(lang)} s</text>
        ))}
      </svg>
    </>
  );
}
