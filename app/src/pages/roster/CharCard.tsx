import type { BuildView, CharacterRow, Problem } from "../../api";
import { SLOTS, activeSetsLabel, artifactCv, fmtCv, fmtValue, statName, totalCv } from "../../build";
import type { StatsEntry } from "../../char_stats";
import { fill, tr, type Lang, type Strings } from "../../i18n";
import { GameIcon, iconUrl, portraitUrl } from "../../icons_media";
import { Stars, errorText, problemText } from "../../ui";

/** The same six stats for everyone: choosing "the useful ones" per character would be
 *  our own rule. Long official names get a shorter label, the full one on hover. */
export const CARD_STATS = ["critRate_", "critDMG_", "atk", "hp", "eleMas", "enerRech_"] as const;
const SHORT: Record<string, "ro_cardEleMas" | "ro_cardEnerRech"> = { eleMas: "ro_cardEleMas", enerRech_: "ro_cardEnerRech" };
export const cardStatName = (t: Strings, key: string) => (SHORT[key] ? t[SHORT[key]] : statName(t, key));

interface Props {
  t: Strings;
  lang: Lang;
  row: CharacterRow;
  build: BuildView | undefined;
  /** gcsim's answer; missing while it is still computing. */
  entry: StatsEntry | undefined;
  /** What gcsim does not know in this build: it cannot compute it. */
  gaps: Problem[];
  name: (k: string) => string;
  icons: Record<string, string>;
  selected: boolean;
  onOpen: () => void;
}

/** One character at a glance: portrait on the left, every text on a plain background. */
export function CharCard({ t, lang, row, build: b, entry, gaps, name, icons, selected, onOpen }: Props) {
  return (
    <button className={`char-card el-${row.element ?? "none"} r${row.rarity} ${selected ? "sel" : ""}`} onClick={onOpen}>
      <span className="char-art"><GameIcon src={portraitUrl(icons, row.key)} className="char-portrait" /></span>
      <span className="char-body">
        <span className="char-line">
          <span className="char-name">{row.name}</span>
          <span className="cons">{`C${row.constellation}`}</span>
        </span>
        <span className="char-line char-sub">
          {b && <span>{fill(t.ro_level, { n: b.level })} · {b.talents.auto}/{b.talents.skill}/{b.talents.burst}</span>}
          <Stars n={row.rarity} />
        </span>
        {row.weapon && (
          <span className="char-weapon">
            <GameIcon src={iconUrl(icons, row.weapon.key)} />
            <span>{row.weapon.name} R{row.weapon.refinement}</span>
          </span>
        )}
        {gaps.length > 0
          ? <span className="warn char-why" title={gaps.map((g) => problemText(t, g, name)).join(" · ")}>{gapLabel(t, gaps)}</span>
          : row.weapon && <CardStats t={t} lang={lang} entry={entry} name={name} />}
        {row.weapon && b
          ? <CardArtifacts t={t} lang={lang} build={b} name={name} icons={icons} />
          : <span className="char-sub">{fill(t.ro_artifacts, { n: row.artifactCount })}</span>}
      </span>
    </button>
  );
}

/** The most specific reason gcsim cannot run this build (character > weapon > set). */
function gapLabel(t: Strings, gaps: Problem[]): string {
  if (gaps.some((g) => g.kind === "characterUnknown")) return t.ro_gapChar;
  if (gaps.some((g) => g.kind === "weaponUnknown")) return t.ro_gapWeapon;
  if (gaps.some((g) => g.kind === "setUnknown")) return t.ro_gapSet;
  return t.ro_gap;
}

/** gcsim's six stats, « … » while it computes, or the reason there are none (never a zero). */
function CardStats({ t, lang, entry, name }: { t: Strings; lang: Lang; entry: StatsEntry | undefined; name: (k: string) => string }) {
  if (entry && "error" in entry) {
    const missing = (entry.error as { code?: string } | null)?.code === "notInstalled";
    return <span className="warn char-why" title={errorText(t, entry.error, name)}>{missing ? t.ro_cardNoGcsim : t.ro_cardStatsError}</span>;
  }
  return (
    <span className="char-stats">
      {CARD_STATS.map((s) => {
        const v = entry?.stats.stats[s];
        return (
          <span key={s} className="char-stat">
            <span title={statName(t, s)}>{cardStatName(t, s)}</span>
            <span className="char-stat-v">{!entry ? "…" : v === undefined ? "–" : fmtValue(s, v, lang)}</span>
          </span>
        );
      })}
    </span>
  );
}

/** Set bonus and Crit Value: the total, then each worn piece. */
function CardArtifacts({ t, lang, build, name, icons }: { t: Strings; lang: Lang; build: BuildView; name: (k: string) => string; icons: Record<string, string> }) {
  const worn = build.artifacts.length > 0;
  return (
    <>
      <span className="char-line char-sets">
        <span>{worn ? activeSetsLabel(build, name, t.ro_noSetBonus) : t.ro_noArtifact}</span>
        {worn && <span className="char-cv">{fmtCv(totalCv(build), lang)} CV</span>}
      </span>
      <span className="char-slots">
        {SLOTS.map((slot) => {
          const a = build.artifacts.find((x) => x.slot === slot);
          const what = `${tr(t, `slot_${slot}`)} · ${a ? name(a.set) : t.ro_noArtifact}`;
          return (
            <span key={slot} className={`char-slot ${a ? "" : "empty"}`} title={what}>
              {a && <GameIcon src={iconUrl(icons, a.set)} />}
              <span className="sr-only">{what} : </span>
              <span className="char-slot-v">{a ? fmtCv(artifactCv(a), lang) : "–"}</span>
            </span>
          );
        })}
      </span>
    </>
  );
}
