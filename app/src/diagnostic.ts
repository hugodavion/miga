// The diagnostics a player copies into a bug report. Only what the app itself knows
// (versions, counts, dates) and the end of the error log. That log can quote a line of a
// simulated configuration (a build), never an identifier; the About box says so.
import type { AboutInfo, CacheInfo, DiagnosticExtra, GcsimStatus, SavedAnalysis } from "./api";

/** One saved ranking as a line: what it holds and whether it still matches the data. */
function rankingLine(label: string, saved: SavedAnalysis | null): string {
  if (!saved) return `${label}: none saved`;
  const a = saved.analysis;
  const when = new Date(saved.created * 1000).toISOString().slice(0, 10);
  return [
    `${label}: ${a.ranked.length} teams`,
    `${saved.iterations} fights`,
    `gcsim ${saved.gcsimTag ?? "unknown"}`,
    `saved ${when}`,
    saved.current ? "up to date" : "out of date",
    `${Math.round(a.seconds)} s`,
    `${a.excluded?.length ?? 0} excluded, ${a.failed} refused, ${a.timedOut} too long`,
  ].join(", ");
}

/** The report text: one fact per line, in English whatever the interface language. */
export function buildDiagnostic(input: {
  info: AboutInfo;
  status: GcsimStatus | null;
  cache: CacheInfo | null;
  extra: DiagnosticExtra | null;
  lang: string;
  current: SavedAnalysis | null;
  potential: SavedAnalysis | null;
  /** Potential computed for the weapons the player owns only. */
  potentialOwned: SavedAnalysis | null;
}): string {
  const { info, status, cache, extra, lang, current, potential, potentialOwned } = input;
  const lines: (string | null)[] = [
    `M.I.G.A. ${info.app}${extra ? ` (${extra.os} ${extra.arch})` : ""}, language ${lang}`,
    `gcsim: ${status?.tag ?? info.gcsimTag} (${status?.installed ? "installed" : "not installed"}${status && status.tag !== status.pinnedTag ? `, adopted; shipped ${status.pinnedTag}` : ", shipped version"})`,
    status?.cached
      ? `KQM rotations: ${status.cached}, fetched ${new Date((status.fetchedAt ?? 0) * 1000).toISOString().slice(0, 10)}${status.durationsKnown ? "" : ", fight lengths unknown"}`
      : "KQM rotations: none",
    `Game data: v${info.data.gameVersion} (${info.data.source.name} ${info.data.source.commit.slice(0, 7)})`,
    cache ? `Cache: ${(cache.bytes / 1048576).toFixed(1)} MB (${cache.files} files)` : null,
    rankingLine("Current ranking", current),
    rankingLine("Potential ranking", potential),
    rankingLine("Potential ranking (owned weapons)", potentialOwned),
  ];
  if (extra && extra.log.length > 0) {
    lines.push("Error log (last lines):", ...extra.log.map((l) => `  ${l}`));
  } else if (extra) {
    lines.push("Error log: empty");
  }
  return lines.filter((l): l is string => l !== null).join("\n");
}
