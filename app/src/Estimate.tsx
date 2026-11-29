import type { Strings } from "./i18n";

/** Shown wherever a number comes from M.I.G.A.'s own engine, not yet validated
 *  against gcsim (docs/PLAN.md, principle 2). */
export function Estimate({ t }: { t: Strings }) {
  return (
    <p className="estimate" title={t.est_note}>
      <span className="estimate-badge">{t.est_badge}</span>
      <span className="small">{t.est_note}</span>
    </p>
  );
}
