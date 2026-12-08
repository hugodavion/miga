import { useAdvice, type AdviceMode } from "../../advice";
import { useEffect, useState } from "react";
import type { ArtifactAdvice, FarmAdvice, MemberWeapons, SetAdvice, SetPiece, SetTrial, SolvedBuild, SolverAdvice, StepGain, WeaponTrial } from "../../api";
import { GainChart, type GainRow } from "../../charts";
import { fill, tr, type Strings } from "../../i18n";
import { num, problemText, Verdict } from "../../ui";
import { GameIcon, iconUrl, useIcons } from "../../icons_media";
import { AdviceControls, se, WhyView } from "./shared";

/** Energy wait per fight (s) above which the optimizer adds Energy Recharge. Our
 *  own limit, not gcsim's: mirrors `ER_WAIT_THRESHOLD` in solver.rs (a test checks). */
export const SOLVER_ER_WAIT_S = 0.5;

const relPct = (gain: number, base: number, lang: string) => {
  if (base <= 0) return "";
  const p = (gain / base) * 100;
  if (Math.abs(p) < 0.1) return "";
  return ` (${p >= 0 ? "+" : "−"}${Math.abs(p).toLocaleString(lang, { maximumFractionDigits: 1 })} %)`;
};

/** Every owned weapon tried on each member with the team's rotation (gcsim).
 *  `only`: show this member alone (the character sheet); `caption`: which team it is measured in. */
export function WeaponTest({ t, lang, entryId, name, only, caption, mode }: {
  t: Strings; lang: string; entryId: string; name: (k: string) => string; only?: string; caption?: string; mode?: AdviceMode;
}) {
  const effectiveMode: AdviceMode = { ...mode, ...(only ? { onlyCharacter: only } : {}) };
  const a = useAdvice<MemberWeapons[]>("weapons", entryId, effectiveMode);
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => { setOpen(null); }, [entryId]);
  const members = a.result?.filter((m) => !only || m.character === only);
  const label = (w: WeaponTrial) => `${name(w.weapon)} R${w.refinement} · ${fill(w.level < 90 ? t.wp_levelOwned : t.ro_level, { n: w.level })}`;
  const weaponGain = (w: WeaponTrial, cur: WeaponTrial): GainRow => ({
    key: `${w.weapon}${w.refinement}${w.level}`, label: `${name(w.weapon)} R${w.refinement}`, note: label(w),
    gain: (w.dps ?? 0) - (cur.dps ?? 0), pm: 1.96 * Math.hypot(se(w.sd, w.iterations), se(cur.sd, cur.iterations)),
  });
  // The same copy raised to level 90: a separate measurement, said as such.
  const at90 = (w?: WeaponTrial) => w?.at90 && (
    <p className="small wp-at90">{fill(t.wp_at90, { weapon: name(w.weapon), dps: num(w.at90.dps, lang), pm: num(1.96 * se(w.at90.sd, w.at90.iterations), lang), it: num(w.at90.iterations, lang) })}</p>
  );
  return (
    <section className="tm-box">
      <h4>{t.wp_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.wp_text}</p></details>
      {caption && <p className="small">{caption}</p>}
      <AdviceControls t={t} lang={lang} kind="weapons" entryId={entryId} state={a} label={t.wp_run} name={name} mode={effectiveMode} />
      {members && (
        <div className="wp-members">
          {members.map((m) => {
            const cur = m.trials.find((w) => w.current);
            const best = m.trials.find((w) => !w.current && w.dps !== null);
            const tried = m.trials.filter((w) => w.dps !== null).length;
            return (
              <div key={m.character} className="wp-member">
                <strong>{name(m.character)}</strong>
                {m.gain !== null && best && cur && <Verdict t={t} gain={m.gain} pm={1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations))} />}
                {m.gain !== null && best && cur && m.gain <= 1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations)) ? (
                  <p className="small muted">{fill(t.wp_tie, { weapon: label(best), current: label(cur), gain: num(m.gain, lang), pm: num(1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations)), lang), it: num(best.iterations, lang) })}</p>
                ) : m.gain !== null && best && cur ? (
                  <p className="small">
                    {fill(t.wp_gain, { weapon: label(best), gain: `${num(m.gain, lang)}${relPct(m.gain, cur.dps ?? 0, lang)}`, pm: num(1.96 * Math.hypot(se(best.sd, best.iterations), se(cur.sd, cur.iterations)), lang), it: num(best.iterations, lang), current: label(cur) })}
                    {best.heldBy && <> {fill(t.wp_heldBy, { name: name(best.heldBy) })}</>}
                  </p>
                ) : (
                  <p className="small muted">{cur ? fill(t.wp_keep, { weapon: label(cur), n: tried }) : t.wp_noCurrent}</p>
                )}
                {m.gain !== null && best && cur ? at90(best) : at90(cur)}
                {cur?.dps != null && <GainChart rows={m.trials.filter((w) => !w.current && w.dps !== null).slice(0, 6).map((w) => weaponGain(w, cur))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />}
                <WhyView t={t} lang={lang} name={name} before={m.before} after={m.after} />
                <button className="btn ghost small" onClick={() => setOpen(open === m.character ? null : m.character)} aria-expanded={open === m.character}>
                  {open === m.character ? t.wp_hideAll : fill(t.wp_showAll, { n: m.trials.length })}
                </button>
                {open === m.character && (
                  <ol className="wp-list small">
                    {m.trials.map((w, i) => (
                      <li key={i} className={w.current ? "current" : ""}>
                        <span>{label(w)}{w.current && ` · ${t.wp_current}`}{w.heldBy && ` · ${fill(t.wp_heldShort, { name: name(w.heldBy) })}`}</span>
                        <span>{w.dps !== null
                          ? `${num(w.dps, lang)} · ${fill(t.margin, { pm: num(1.96 * se(w.sd, w.iterations), lang) })} · ${fill(t.wp_fights, { n: num(w.iterations, lang) })}`
                          : w.problems.length ? w.problems.map((p) => problemText(t, p, name)).join(" ; ") : t.wp_notSimulated}</span>
                        {w.at90 && <span className="wp-at90-row muted">{fill(t.wp_at90Short, { dps: num(w.at90.dps, lang), pm: num(1.96 * se(w.at90.sd, w.at90.iterations), lang), it: num(w.at90.iterations, lang) })}</span>}
                      </li>
                    ))}
                  </ol>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}

/** Owned 5★ artifacts tried slot by slot; changes kept one at a time (gcsim). */
export function ArtifactTest({ t, lang, entryId, name, mode, only }: { t: Strings; lang: string; entryId: string; name: (k: string) => string; mode?: AdviceMode; only?: string }) {
  const icons = useIcons();
  const effectiveMode: AdviceMode = { ...mode, ...(only ? { onlyCharacter: only } : {}) };
  const a = useAdvice<ArtifactAdvice>("artifacts", entryId, effectiveMode);
  const [copiedSwaps, setCopiedSwaps] = useState(false);
  useEffect(() => { setCopiedSwaps(false); }, [entryId]);
  const advice = a.result;
  const swaps = advice?.swaps.filter((s) => !only || s.character === only) ?? [];
  const stat = (k: string) => tr(t, `stat_${k}`);
  const value = (k: string, v: number) => (k.endsWith("_") ? `${v.toLocaleString(lang, { maximumFractionDigits: 1 })} %` : num(v, lang));
  return (
    <section className="tm-box">
      <div className="row" style={{ marginTop: 0, justifyContent: "space-between", gap: 8 }}>
        <h4>{t.ar_title}</h4>
        {swaps.length > 0 && (
          <button className="btn ghost small" onClick={() => {
            const lines = swaps.map((s) => {
              const held = s.heldBy ? ` (${fill(t.wp_heldShort, { name: name(s.heldBy) })})` : "";
              const subs = s.substats.map(([k, v]) => `${stat(k)} ${value(k, v)}`).join(", ");
              return `- ${name(s.character)} · ${tr(t, `slot_${s.slot}`)}: ${name(s.set)}, ${stat(s.mainStat)} +${s.level}${held} [${subs}]`;
            });
            navigator.clipboard?.writeText(lines.join("\n")).then(() => {
              setCopiedSwaps(true);
              setTimeout(() => setCopiedSwaps(false), 2000);
            }).catch(() => {});
          }}>{copiedSwaps ? t.ar_copiedSwaps : t.ar_copySwaps}</button>
        )}
      </div>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.ar_text}</p></details>
      <AdviceControls t={t} lang={lang} kind="artifacts" entryId={entryId} state={a} label={t.ar_run} name={name} mode={effectiveMode} />
      {advice && (swaps.length === 0 ? (
        <p className="small muted">{fill(t.ar_none, { n: num(advice.tried, lang) })}</p>
      ) : (
        <>
          <GainChart rows={swaps.map((s, i) => ({ key: String(i), label: `${i + 1}. ${name(s.character)} · ${tr(t, `slot_${s.slot}`)}`, gain: s.dps - s.baseDps, pm: 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)) }))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />
          <ol className="ar-list">
            {swaps.map((s, i) => {
              const gain = s.dps - s.baseDps;
              const pm = 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations));
              return (
                <li key={i}>
                  <div>
                    <GameIcon src={iconUrl(icons, s.set)} />{" "}
                    <strong>{name(s.character)}</strong> · {tr(t, `slot_${s.slot}`)} : {name(s.set)}, {stat(s.mainStat)}, {s.rarity}★ +{s.level}
                    {s.heldBy && <span className="muted"> · {fill(t.wp_heldShort, { name: name(s.heldBy) })}</span>}
                  </div>
                  <div className="small muted">{s.substats.map(([k, v]) => `${stat(k)} ${value(k, v)}`).join(" · ")}</div>
                  <div className="small"><Verdict t={t} gain={gain} pm={pm} /> {fill(t.ar_step, { gain: `${num(gain, lang)}${relPct(gain, s.baseDps, lang)}`, pm: num(pm, lang) })}</div>
                  <WhyView t={t} lang={lang} name={name} before={s.before} after={s.after} />
                </li>
              );
            })}
          </ol>
          {advice.combined && (
            <p className="ar-total">{fill(t.ar_total, {
              gain: `${num(advice.combined.dps - advice.combined.baseDps, lang)}${relPct(advice.combined.dps - advice.combined.baseDps, advice.combined.baseDps, lang)}`,
              from: num(advice.combined.baseDps, lang), to: num(advice.combined.dps, lang),
              pm: num(1.96 * Math.hypot(se(advice.combined.sd, advice.combined.iterations), se(advice.combined.baseSd, advice.combined.iterations)), lang),
              it: num(advice.combined.iterations, lang), n: num(advice.tried, lang),
            })}</p>
          )}
        </>
      ))}
    </section>
  );
}

/** Every 4-piece and 2+2 set each member can wear, measured with the set worn (gcsim). */
export function SetTest({ t, lang, entryId, name, mode, only, caption }: {
  t: Strings; lang: string; entryId: string; name: (k: string) => string; mode?: AdviceMode; only?: string; caption?: string;
}) {
  const icons = useIcons();
  const effectiveMode: AdviceMode = { ...mode, ...(only ? { onlyCharacter: only } : {}) };
  const a = useAdvice<SetAdvice>("sets", entryId, effectiveMode);
  const farm = useAdvice<FarmAdvice>("farm", entryId, effectiveMode);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const advice = a.result;
  const setMembers = advice?.members.filter((m) => !only || m.character === only);
  const farmMembers = farm.result?.members.filter((m) => !only || m.character === only);
  const line = (s: SetTrial) => {
    const gain = s.dps - s.baseDps;
    const pm = 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations));
    const sign = (gain >= 0 ? "+" : "−") + num(Math.abs(gain), lang) + relPct(gain, s.baseDps, lang);
    return fill(Math.abs(gain) <= pm ? t.st_tie : t.st_gain, { gain: sign, pm: num(pm, lang), it: num(s.iterations, lang) });
  };
  const row = (s: SetTrial) => (
    <li key={s.set + (s.second ?? "")}>
      <div><Verdict t={t} gain={s.dps - s.baseDps} pm={1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations))} /> <strong>{s.second ? fill(t.st_pair, { a: name(s.set), b: name(s.second) }) : name(s.set)}</strong> · <span className={s.dps - s.baseDps > 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)) ? "st-gain" : "muted"}>{line(s)}</span></div>
      <div className="small muted">{s.pieces.map((p) => `${tr(t, `slot_${p.slot}`)} : ${s.second && p.set ? `${name(p.set)}, ` : ""}${tr(t, `stat_${p.mainStat}`)} +${p.level}${p.current ? ` (${t.st_wearing})` : p.heldBy ? ` (${fill(t.wp_heldShort, { name: name(p.heldBy) })})` : ""}${fmtSubstats(p, t, lang)}`).join(" · ")}</div>
      <WhyView t={t} lang={lang} name={name} before={s.before} after={s.after} />
    </li>
  );
  return (
    <section className="tm-box">
      <h4>{t.st_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.st_text}</p></details>
      {caption && <p className="small">{caption}</p>}
      <AdviceControls t={t} lang={lang} kind="sets" entryId={entryId} state={a} label={t.st_run} name={name} mode={effectiveMode} />
      {setMembers && (
        <div className="wp-members">
          {setMembers.map((m) => {
            const confirmed = m.sets.filter((s) => s.iterations > 30);
            const rest = m.sets.filter((s) => s.iterations <= 30);
            return (
              <div className="wp-member" key={m.character}>
                <p><strong>{name(m.character)}</strong></p>
                {m.sets.length === 0 ? <p className="small muted">{t.st_none}</p> : (
                  <>
                    <GainChart rows={confirmed.map((s, i) => ({ key: s.set + (s.second ?? ""), label: `${i + 1}. ` + (s.second ? fill(t.st_pair, { a: name(s.set), b: name(s.second) }) : name(s.set)), gain: s.dps - s.baseDps, pm: 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations)) }))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />
                    <ol className="ar-list">{confirmed.map(row)}</ol>
                  </>
                )}
                {rest.length > 0 && (
                  <>
                    <button className="btn ghost small" onClick={() => setOpen((o) => ({ ...o, [m.character]: !o[m.character] }))}>
                      {open[m.character] ? t.st_less : fill(t.st_more, { n: rest.length })}
                    </button>
                    {open[m.character] && <ol className="ar-list" start={confirmed.length + 1}>{rest.map(row)}</ol>}
                  </>
                )}
              </div>
            );
          })}
        </div>
      )}

      <hr style={{ border: "none", borderTop: "1px solid var(--border)", margin: "18px 0" }} />
      <h4>{t.fm_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.fm_text}</p></details>
      <AdviceControls t={t} lang={lang} kind="farm" entryId={entryId} state={farm} label={t.fm_run} name={name} mode={effectiveMode} />
      {farmMembers && (
        <div className="wp-members">
          {farmMembers.map((m) => (
            <div className="wp-member" key={m.character}>
              <p><strong>{name(m.character)}</strong></p>
              {m.sets.length === 0 ? <p className="small muted">{t.fm_none}</p> : (
                <ol className="ar-list">
                  {m.sets.map((s) => {
                    const gain = s.dps - s.baseDps;
                    const pm = 1.96 * Math.hypot(se(s.sd, s.iterations), se(s.baseSd, s.iterations));
                    return (
                      <li key={s.set}>
                        <div>
                          <Verdict t={t} gain={gain} pm={pm} />{" "}
                          <GameIcon src={iconUrl(icons, s.set)} />{" "}
                          <strong>{name(s.set)}</strong>{" "}
                          · <span className="st-gain">{fill(t.st_gain, { gain: `+${num(gain, lang)}`, pm: num(pm, lang), it: num(s.iterations, lang) })}</span>{" "}
                          <span className="small muted">({fill(t.fm_ownedSlots, { n: s.ownedSlots })})</span>
                        </div>
                      </li>
                    );
                  })}
                </ol>
              )}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

/** Each member raised one step at a time, measured alone (gcsim). */
export function ProgressionTest({ t, lang, entryId, name, mode, only }: { t: Strings; lang: string; entryId: string; name: (k: string) => string; mode?: AdviceMode; only?: string }) {
  const effectiveMode: AdviceMode = { ...mode, ...(only ? { onlyCharacter: only } : {}) };
  const a = useAdvice<StepGain[]>("progression", entryId, effectiveMode);
  const gains = a.result?.filter((g) => !only || g.character === only);
  const label = (g: StepGain) => fill(tr(t, `pg_${g.step}`), { from: g.from, to: g.to });
  return (
    <section className="tm-box">
      <h4>{t.pg_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{t.pg_text}</p></details>
      <AdviceControls t={t} lang={lang} kind="progression" entryId={entryId} state={a} label={t.pg_run} name={name} mode={effectiveMode} />
      {gains && (gains.length === 0 ? <p className="small muted">{t.pg_none}</p> : (<>
        <GainChart rows={gains.map((g, i) => ({ key: String(i), label: `${name(g.character)} · ${label(g)}`, gain: g.dps - g.baseDps, pm: 1.96 * Math.hypot(se(g.sd, g.iterations), se(g.baseSd, g.iterations)) }))} format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains} />
        <ol className="wp-list small">
          {gains.map((g, i) => {
            const pm = 1.96 * Math.hypot(se(g.sd, g.iterations), se(g.baseSd, g.iterations));
            const gain = g.dps - g.baseDps;
            return (
              <li key={i}>
                <span><strong>{name(g.character)}</strong> · {label(g)}</span>
                <span className={Math.abs(gain) <= pm ? "muted" : gain > 0 ? "" : "warn"}>
                  <Verdict t={t} gain={gain} pm={pm} /> {fill(t.pg_tie, { gain: `${gain >= 0 ? "+" : "−"}${num(Math.abs(gain), lang)}${relPct(gain, g.baseDps, lang)}`, pm: num(pm, lang) })}
                </span>
                <WhyView t={t} lang={lang} name={name} before={g.before} after={g.after} />
              </li>
            );
          })}
        </ol>
      </>))}
    </section>
  );
}

/** Compact substat list so the player can spot the exact artifact in their in-game bag. */
function fmtSubstats(p: SetPiece, t: Strings, lang: string): string {
  if (!p.substats || p.substats.length === 0) return "";
  return " [" + p.substats.map(([k, v]) =>
    `${tr(t, `stat_${k}`)} ${k.endsWith("_") ? `${v.toLocaleString(lang, { maximumFractionDigits: 1 })} %` : num(v, lang)}`
  ).join(", ") + "]";
}

/** Coupled global build solver: weapon × sets × 5★ artifacts under the rotation's ER threshold. */
export function SolverTest({ t, lang, entryId, team, name, mode, only, caption }: {
  t: Strings; lang: string; entryId: string; team?: string[]; name: (k: string) => string; mode?: AdviceMode; only?: string; caption?: string;
}) {
  const icons = useIcons();
  const [weaponLvl90, setWeaponLvl90] = useState(!!mode?.maxLevels);
  const [erInputs, setErInputs] = useState<Record<string, string>>({});
  const [copiedPlan, setCopiedPlan] = useState(false);
  useEffect(() => { if (mode?.maxLevels) setWeaponLvl90(true); }, [mode?.maxLevels]);
  useEffect(() => { setCopiedPlan(false); setErInputs({}); }, [entryId]);
  const parsedErFloors: Record<string, number> = {};
  for (const [k, raw] of Object.entries(erInputs)) {
    const v = Number(raw);
    if (raw.trim() !== "" && Number.isFinite(v) && v > 100) {
      parsedErFloors[k] = Math.round(Math.min(400, Math.max(100, v)));
    }
  }
  const activeFloorCount = Object.keys(parsedErFloors).length;
  const solverMode: AdviceMode = {
    ...mode,
    weaponLvl90,
    onlyCharacter: only,
    ...(activeFloorCount > 0 ? { erFloors: parsedErFloors } : {}),
  };
  const a = useAdvice<SolverAdvice>("solver", entryId, solverMode);
  const advice = a.result;
  const members = advice?.members.filter((m) => !only || m.character === only);
  const erCharacters = only
    ? [only]
    : (team && team.length > 0 ? team : advice?.members.map((m) => m.character) ?? []);
  const setLabel = (sets: string[]) =>
    sets.length === 0 ? t.sv_rainbow
      : sets.length === 1 ? name(sets[0])
      : fill(t.st_pair, { a: name(sets[0]), b: name(sets[1]) });
  const line = (b: SolvedBuild) => {
    const gain = b.dps - b.baseDps;
    const pm = 1.96 * Math.hypot(se(b.sd, b.iterations), se(b.baseSd, b.iterations));
    const sign = (gain >= 0 ? "+" : "−") + num(Math.abs(gain), lang) + relPct(gain, b.baseDps, lang);
    return fill(Math.abs(gain) <= pm ? t.st_tie : t.st_gain, { gain: sign, pm: num(pm, lang), it: num(b.iterations, lang) });
  };
  return (
    <section className="tm-box">
      <h4>{t.sv_title}</h4>
      <details className="method"><summary>{t.method}</summary><p className="small muted">{fill(t.sv_text, { s: SOLVER_ER_WAIT_S.toLocaleString(lang) })}</p></details>
      {caption && <p className="small">{caption}</p>}
      <label className="small muted" style={{ display: "inline-flex", alignItems: "center", gap: 6, marginBottom: 8, cursor: a.busy ? "default" : "pointer" }}>
        <input type="checkbox" checked={weaponLvl90} disabled={a.busy} onChange={(e) => setWeaponLvl90(e.target.checked)} />
        {t.sv_weaponLvl90}
      </label>
      {erCharacters.length > 0 && (
        <details className="sv-er-panel">
          <summary className="small muted">
            {t.sv_erFloorsTitle}
            {activeFloorCount > 0 && (
              <span className="sv-badge up" style={{ marginLeft: 6 }}>
                {fill(t.sv_erFloorsActive, { n: activeFloorCount })}
              </span>
            )}
          </summary>
          <p className="small muted" style={{ margin: "6px 0 8px" }}>{fill(t.sv_erFloorsHint, { s: SOLVER_ER_WAIT_S.toLocaleString(lang) })}</p>
          <div className="sv-er-grid">
            {erCharacters.map((c) => (
              <label key={c} className="sv-er-item">
                <span className="sv-er-who">
                  <GameIcon src={iconUrl(icons, c)} />
                  <span>{name(c)}</span>
                </span>
                <span className="sv-er-input-wrap">
                  <input
                    type="number"
                    min={100}
                    max={350}
                    step={5}
                    placeholder="Auto"
                    disabled={a.busy}
                    value={erInputs[c] ?? ""}
                    onChange={(e) => setErInputs((prev) => ({ ...prev, [c]: e.target.value }))}
                  />
                  <span className="muted">%</span>
                </span>
              </label>
            ))}
          </div>
          {activeFloorCount > 0 && (
            <button
              type="button"
              className="btn ghost small"
              style={{ marginTop: 8 }}
              disabled={a.busy}
              onClick={() => setErInputs({})}
            >
              {t.sv_erFloorsReset}
            </button>
          )}
        </details>
      )}
      <AdviceControls t={t} lang={lang} kind="solver" entryId={entryId} state={a} label={t.sv_run} name={name} mode={solverMode} />
      {(() => {
        const planMembers = only
          ? (members ?? []).filter((m) => {
              const b = m.builds[0];
              return b && (!b.weaponCurrent || b.weaponSimulatedAt90 || b.pieces.some((p) => !p.current));
            })
          : advice?.combined
            ? advice.members.filter((m) => advice.combined!.changed.includes(m.character) && m.builds[0])
            : [];
        if (planMembers.length === 0) return null;
        return (
          <div className="tm-box" style={{ marginTop: 10 }}>
            {!only && advice?.combined && (
              <p className="ar-total" style={{ margin: 0 }}>{fill(t.sv_combined, {
                who: advice.combined.changed.map(name).join(", "),
                gain: num(advice.combined.dps - advice.combined.baseDps, lang),
                from: num(advice.combined.baseDps, lang),
                to: num(advice.combined.dps, lang),
                pm: num(1.96 * Math.hypot(se(advice.combined.sd, advice.combined.iterations), se(advice.combined.baseSd, advice.combined.iterations)), lang),
                it: num(advice.combined.iterations, lang),
              })}</p>
            )}
            <div className="row" style={{ justifyContent: "space-between", alignItems: "center", marginTop: !only && advice?.combined ? 10 : 0, marginBottom: 4 }}>
              <strong className="small">{t.sv_actionTitle}</strong>
              <button className="btn ghost small" onClick={() => {
                const lines = planMembers.map((m) => {
                  const b = m.builds[0];
                  const parts: string[] = [];
                  if (!b.weaponCurrent || b.weaponSimulatedAt90) {
                    const lv = b.weaponSimulatedAt90 ? fill(t.sv_levelTo90, { n: b.weaponLevel }) : fill(t.ro_level, { n: b.weaponLevel });
                    const held = b.weaponHeldBy ? ` [${fill(t.wp_heldShort, { name: name(b.weaponHeldBy) })}]` : "";
                    parts.push(`${name(b.weaponKey)} R${b.refinement} (${lv})${held}`);
                  }
                  for (const p of b.pieces.filter((x) => !x.current)) {
                    const held = p.heldBy ? ` (${fill(t.wp_heldShort, { name: name(p.heldBy) })})` : "";
                    parts.push(`${tr(t, `slot_${p.slot}`)} ${p.set ? name(p.set) + " " : ""}${tr(t, `stat_${p.mainStat}`)} +${p.level}${held}${fmtSubstats(p, t, lang)}`);
                  }
                  return `- ${name(m.character)}: ${parts.join(" | ")}`;
                });
                navigator.clipboard.writeText(lines.join("\n")).then(() => {
                  setCopiedPlan(true);
                  setTimeout(() => setCopiedPlan(false), 2000);
                }).catch(() => {});
              }}>{copiedPlan ? t.sv_actionCopied : t.sv_actionCopy}</button>
            </div>
            <div className="sv-plan">
              {planMembers.map((m) => {
                const b = m.builds[0];
                const swapWeapon = !b.weaponCurrent || b.weaponSimulatedAt90;
                const swapPieces = b.pieces.filter((p) => !p.current);
                return (
                  <div key={m.character} className="sv-plan-card">
                    <div className="sv-plan-head">
                      <GameIcon src={iconUrl(icons, m.character)} className="gm-avatar" />
                      <strong>{name(m.character)}</strong>
                    </div>
                    {swapWeapon && (
                      <div className="sv-plan-weapon">
                        <GameIcon src={iconUrl(icons, b.weaponKey)} />
                        <strong>{name(b.weaponKey)}</strong>
                        <span className="sv-badge">R{b.refinement}</span>
                        <span className={`sv-badge ${b.weaponSimulatedAt90 ? "up" : ""}`}>
                          {b.weaponSimulatedAt90 ? fill(t.sv_levelTo90, { n: b.weaponLevel }) : fill(t.ro_level, { n: b.weaponLevel })}
                        </span>
                        {b.weaponHeldBy && (
                          <span className="sv-badge held">→ {fill(t.wp_heldShort, { name: name(b.weaponHeldBy) })}</span>
                        )}
                      </div>
                    )}
                    {swapPieces.length > 0 && (
                      <div className="sv-plan-grid">
                        {swapPieces.map((p, idx) => (
                          <div key={`${p.slot}-${idx}`} className="sv-plan-piece">
                            <div className="sv-plan-piece-top">
                              {p.set && <GameIcon src={iconUrl(icons, p.set)} />}
                              <span className="sv-slot">{tr(t, `slot_${p.slot}`)}</span>
                              <span className="sv-badge">+{p.level}</span>
                              {p.heldBy && (
                                <span className="sv-badge held">{fill(t.wp_heldShort, { name: name(p.heldBy) })}</span>
                              )}
                            </div>
                            <div className="sv-plan-main">
                              <strong>{tr(t, `stat_${p.mainStat}`)}</strong>
                              {p.set && <span className="muted"> · {name(p.set)}</span>}
                            </div>
                            {p.substats && p.substats.length > 0 && (
                              <div className="sv-plan-subs">
                                {p.substats.map(([sk, sv]) => {
                                  const cls = sk === "critRate_" || sk === "critDMG_" ? "crit" : sk === "enerRech_" ? "er" : "";
                                  const val = sk.endsWith("_") ? `${sv.toLocaleString(lang, { maximumFractionDigits: 1 })}%` : num(sv, lang);
                                  return (
                                    <span key={sk} className={`sv-sub ${cls}`}>
                                      {tr(t, `stat_${sk}`)} {val}
                                    </span>
                                  );
                                })}
                              </div>
                            )}
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        );
      })()}
      {members && (
        <div className="wp-members">
          {members.map((m) => (
            <div className="wp-member" key={m.character}>
              <p>
                <strong>{name(m.character)}</strong>{" "}
                <span className="small muted">
                  {m.erFloorApplied != null
                    ? fill(t.sv_erFloorNote, { cur: num(m.baseEr, lang), floor: num(m.erFloorApplied, lang) })
                    : m.baseEnergyWait >= SOLVER_ER_WAIT_S
                      ? fill(t.sv_erNeed, { cur: num(m.baseEr, lang), wait: m.baseEnergyWait.toLocaleString(lang, { maximumFractionDigits: 1 }), target: num(m.erTarget, lang) })
                      : fill(t.sv_erOk, { cur: num(m.baseEr, lang), s: SOLVER_ER_WAIT_S.toLocaleString(lang) })}
                </span>
              </p>
              {m.builds.length === 0 ? <p className="small muted">{t.sv_none}</p> : (
                <>
                  <GainChart
                    rows={m.builds.map((b, i) => ({
                      key: `${b.weapon}-${i}`,
                      label: `${i + 1}. ${name(b.weaponKey)} R${b.refinement} · ${setLabel(b.sets)}`,
                      gain: b.dps - b.baseDps,
                      pm: 1.96 * Math.hypot(se(b.sd, b.iterations), se(b.baseSd, b.iterations)),
                    }))}
                    format={(v) => num(v, lang)} zeroLabel={t.ch_zero} marginText={(pm) => fill(t.margin, { pm })} label={t.ch_gains}
                  />
                  <ol className="ar-list">
                    {m.builds.map((b, i) => {
                      const gain = b.dps - b.baseDps;
                      const pm = 1.96 * Math.hypot(se(b.sd, b.iterations), se(b.baseSd, b.iterations));
                      return (
                        <li key={`${b.weapon}-${i}`}>
                          <div>
                            <Verdict t={t} gain={gain} pm={pm} />{" "}
                            <GameIcon src={iconUrl(icons, b.weaponKey)} />{" "}
                            <strong>{name(b.weaponKey)} R{b.refinement}</strong>{" "}
                            <span className="small muted">({b.weaponSimulatedAt90 ? fill(t.sv_levelTo90, { n: b.weaponLevel }) : fill(t.ro_level, { n: b.weaponLevel })}{b.weaponCurrent ? `, ${t.st_wearing}` : b.weaponHeldBy ? `, ${fill(t.wp_heldShort, { name: name(b.weaponHeldBy) })}` : ""})</span>{" "}
                            · {b.sets.map((s) => <GameIcon key={s} src={iconUrl(icons, s)} />)}{" "}
                            <strong>{setLabel(b.sets)}</strong>{" "}
                            · <span className={gain > pm ? "st-gain" : "muted"}>{line(b)}</span>
                          </div>
                          <div className="small muted">
                            {b.pieces.map((p) => `${tr(t, `slot_${p.slot}`)} : ${p.set ? `${name(p.set)}, ` : ""}${tr(t, `stat_${p.mainStat}`)} +${p.level}${p.current ? ` (${t.st_wearing})` : p.heldBy ? ` (${fill(t.wp_heldShort, { name: name(p.heldBy) })})` : ""}${fmtSubstats(p, t, lang)}`).join(" · ")}
                          </div>
                          <WhyView t={t} lang={lang} name={name} before={b.before} after={b.after} />
                        </li>
                      );
                    })}
                  </ol>
                </>
              )}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
