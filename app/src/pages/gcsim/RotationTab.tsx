// The Rotation tab: ONE fight gcsim played with the team's rotation, shown as logged
// (who took the field when, which actions, with gcsim's own parameters). Nothing is
// read from the rotation script and nothing is interpreted: no "opening", no "loop".
import { useEffect, useRef, useState, type ReactElement } from "react";
import { api, type RotationSample, type SampleAction } from "../../api";
import { fill, type Strings } from "../../i18n";
import { GameIcon, iconUrl, useIcons } from "../../icons_media";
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

/** A run of field turns shown once: `times` consecutive exact copies, from `from` s
 *  until `until` s (start of what follows, or the end of the fight). */
export interface Block { turns: Turn[]; times: number; from: number; until: number }

/** Identity of a turn, instants left out: character, actions, params and counts. */
const turnKey = (t: Turn) => JSON.stringify([t.character, t.acts.map((a) => [a.action, a.params, a.count])]);

/** Groups consecutive runs of strictly identical turns. Greedy: at each position the
 *  run whose repeats cover the most turns wins. Equality only, nothing is named a
 *  "loop": a run that changes by one action is not grouped. */
export function repeatBlocks(turns: Turn[], end: number): Block[] {
  const keys = turns.map(turnKey);
  const blocks: Block[] = [];
  let i = 0;
  while (i < turns.length) {
    let best = { len: 1, times: 1 };
    for (let len = 1; i + 2 * len <= turns.length; len++) {
      let times = 1;
      while (i + (times + 1) * len <= turns.length
        && keys.slice(i + times * len, i + (times + 1) * len).every((k, j) => k === keys[i + j])) times++;
      if (times > 1 && len * times > best.len * best.times) best = { len, times };
    }
    const next = i + best.len * best.times;
    blocks.push({ turns: turns.slice(i, i + best.len), times: best.times, from: turns[i].at, until: turns[next]?.at ?? end });
    i = next;
  }
  return blocks;
}

/** Seconds shown at once on the timeline; the slider moves this window. */
const WINDOW = 30;
const STEP = 5;
const LANE_H = 26;
const LABEL_W = 84;
const WIDTH = 640;

/** Label of a gcsim action; an action without a label is shown as gcsim wrote it. */
const actionLabel = (t: Strings, a: string) => (t as Record<string, string>)[`gc_act_${a}`] ?? a;

export function RotationTab({ t, lang = "fr", entryId, potential, author, startEnergy, name, description, characterDps, fights, shareBuild, element = {}, builtAt }: {
  t: Strings; lang?: string; entryId: string; potential: boolean;
  /** Potential before "Optimiser": the published build as the author wrote it. */
  author: boolean;
  startEnergy?: Record<string, number>;
  name: (k: string) => string;
  /** The author's description of the rotation on KQM, shown as is. */
  description?: string;
  /** GOOD key → DPS measured by gcsim for the ranked team, and over how many fights. */
  characterDps?: Record<string, number>;
  fights?: number;
  /** Which build those shares were measured on (it can differ from the fight below). */
  shareBuild?: string;
  /** GOOD key → element, for colours. */
  element?: Record<string, string>;
  /** When the optimised build was computed: optimising the same team again makes the
   *  fight on screen belong to the old build, so it is dropped and read again. */
  builtAt?: number;
}) {
  // undefined = still reading what was kept, null = nothing kept yet.
  const [sample, setSample] = useState<RotationSample | null | undefined>(undefined);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [from, setFrom] = useState(0);
  const icons = useIcons();

  // The team currently shown: a run started for another one must not land here.
  const shown = useRef("");
  useEffect(() => {
    let live = true;
    shown.current = `${entryId}|${potential}|${author}|${builtAt}`;
    setSample(undefined); setError(null); setFrom(0); setRunning(false);
    api.gcsimRotationSample(entryId, potential, author, false)
      .then((s) => live && setSample(s))
      .catch((e) => { if (live) { setSample(null); setError(errorText(t, e, name)); } });
    return () => { live = false; };
  }, [entryId, potential, author, builtAt]); // eslint-disable-line react-hooks/exhaustive-deps

  const run = () => {
    const mine = shown.current;
    const still = () => shown.current === mine;
    setRunning(true); setError(null);
    api.gcsimRotationSample(entryId, potential, author, true)
      .then((s) => { if (still()) setSample(s); })
      .catch((e) => { if (still()) setError(errorText(t, e, name)); })
      .finally(() => { if (still()) setRunning(false); });
  };

  const sec = (s: number) => s.toLocaleString(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const energy = startEnergy && Object.keys(startEnergy).length > 0
    ? fill(t.gc_startEnergyZero, { names: Object.entries(startEnergy).map(([k, v]) => `${name(k)} ${v}`).join(", ") })
    : t.gc_startEnergyFull;
  const build = author ? t.gc_rotBuildAuthor : potential ? t.gc_rotBuildOptimised : t.gc_rotBuildYours;
  const color = (k: string) => `var(--${element[k] || "ash"}, var(--ash))`;
  const face = (k: string) => <GameIcon src={iconUrl(icons, k)} className="gm-avatar rot-face" />;
  // Share of the summed per-member DPS gcsim measured, largest first.
  const total = Object.values(characterDps ?? {}).reduce((a, b) => a + b, 0);
  const shares = total > 0 ? Object.entries(characterDps ?? {}).sort((a, b) => b[1] - a[1]) : [];

  return (
    <section className="rot">
      {description && (
        <blockquote className="rot-desc">
          <div className="small muted">{t.gc_rotAuthorDesc}</div>
          <div>{description}</div>
        </blockquote>
      )}
      {shares.length > 0 && (
        <div>
          <h4>{fill(t.gc_rotShare, { n: (fights ?? 0).toLocaleString(lang), build: shareBuild ?? "" })}</h4>
          <div className="rot-share">
            {shares.map(([k, v]) => (
              <div key={k} className="rot-share-row">
                {face(k)}
                <span className="rot-share-name">{name(k)}</span>
                <span className="rot-share-bar"><span style={{ width: `${(v / shares[0][1]) * 100}%`, background: color(k) }} /></span>
                <span className="rot-share-pct">{Math.round((v / total) * 100)} %</span>
              </div>
            ))}
          </div>
        </div>
      )}
      <p className="small muted">{t.gc_rotStart} <span>{energy}</span>.</p>
      {error && <p className="small warn rot-error">{error}</p>}
      {sample === undefined && <p className="muted">…</p>}
      {sample === null && (
        <div className="row" style={{ gap: 6, marginTop: 0 }}>
          <button className="btn" disabled={running} onClick={run}>{running ? t.gc_running : t.gc_rotRun}</button>
          {/* Stops this fight only: the other calculations keep their own flag. */}
          {running && <button className="btn ghost small" onClick={() => api.gcsimCancel("rotation")}>{t.gc_cancel}</button>}
        </div>
      )}
      {sample && <Played t={t} sample={sample} header={fill(t.gc_rotHeader, { version: sample.simVersion, seed: sample.seed, build })}
        from={from} setFrom={setFrom} sec={sec} name={name} lang={lang} face={face} color={color} />}
    </section>
  );
}

function Played({ t, sample, header, from, setFrom, sec, name, lang, face, color }: {
  t: Strings; sample: RotationSample; header: string; from: number; setFrom: (n: number) => void;
  sec: (s: number) => string; name: (k: string) => string; lang: string;
  face: (k: string) => ReactElement; color: (k: string) => string;
}) {
  const blocks = repeatBlocks(fieldTurns(sample.actions), sample.duration);
  // Lanes in order of first appearance on the field (as logged).
  const lanes = [...new Set(sample.actions.map((a) => a.character))];
  const maxFrom = Math.max(0, Math.ceil((sample.duration - WINDOW) / STEP) * STEP);
  const x = (at: number) => LABEL_W + ((at - from) / WINDOW) * (WIDTH - LABEL_W - 10);
  // Both ends included: the last action can fall exactly on the end of the last window.
  const inWindow = sample.actions.filter((a) => a.at >= from && a.at <= from + WINDOW);
  const height = lanes.length * LANE_H + 22;
  const turnRow = (turn: Turn, key: number, at: boolean) => (
    <div key={key} className="rot-turn">
      <span className="rot-at muted">{at ? `${sec(turn.at)} s` : ""}</span>
      <span className="rot-who">{face(turn.character)}<strong>{name(turn.character)}</strong></span>
      <span className="rot-acts">
        {turn.acts.map((a, j) => (
          <span key={j} className={`rot-pill ${a.action}`}>
            <span>{actionLabel(t, a.action)}{a.count > 1 ? ` ×${a.count}` : ""}</span>
            {a.params.map((p) => <span key={p} className="rot-param" title={t.gc_rotParamHelp}>{p}</span>)}
          </span>
        ))}
      </span>
    </div>
  );
  return (
    <>
      <p className="small muted">{header}</p>
      <div className="rot-timeline-head">
        <h4>{t.gc_rotTimeline}</h4>
        <span data-testid="rot-window" className="small muted">{fill(t.gc_rotWindow, { from, to: Math.min(from + WINDOW, Math.ceil(sample.duration)) })}</span>
      </div>
      {maxFrom > 0 && (
        <input type="range" min={0} max={maxFrom} step={STEP} value={from} aria-label={t.gc_rotTimeline}
          onChange={(e) => setFrom(Number(e.target.value))} />
      )}
      <svg className="rot-svg" viewBox={`0 0 ${WIDTH} ${height}`} role="img" aria-label={t.gc_rotTimeline}>
        {lanes.map((c, i) => (
          <g key={c}>
            <circle cx={7} cy={i * LANE_H + LANE_H / 2} r={5} style={{ fill: color(c) }} />
            <text x={18} y={i * LANE_H + LANE_H / 2 + 4} className="rot-lane">{name(c)}</text>
            <line x1={LABEL_W} x2={WIDTH - 10} y1={i * LANE_H + LANE_H / 2} y2={i * LANE_H + LANE_H / 2} className="rot-axis" style={{ stroke: color(c) }} />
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
      <h4>{t.gc_rotSequence}</h4>
      <div className="rot-seq">
        {blocks.map((b, i) => b.times === 1
          ? turnRow(b.turns[0], i, true)
          : (
            <div key={i} className="rot-repeat">
              <div className="rot-repeat-head">
                {/* A repeated block always has 2+ turns: consecutive actions of one character are already one turn. */}
                <span className="small muted">{fill(t.gc_rotRepeat, { n: b.turns.length })}</span>
                <span className="rot-repeat-times">{fill(t.gc_rotRepeatTimes, { times: b.times, from: sec(b.from), to: sec(b.until) })}</span>
              </div>
              {b.turns.map((turn, j) => turnRow(turn, j, false))}
            </div>
          ))}
      </div>
    </>
  );
}
