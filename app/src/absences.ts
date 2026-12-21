// Why an owned character can be in no ranking, as the backend reads it from gcsim's
// key catalog and the rotations: the same sentence on the teams page and on the sheet.
import { useEffect, useState } from "react";
import { api, type Absence, type Absences } from "./api";
import { fill, type Strings } from "./i18n";

/** The absent characters, read again when `dep` changes; null until then. */
export function useAbsences(dep?: unknown): Absences | null {
  const [absences, setAbsences] = useState<Absences | null>(null);
  useEffect(() => {
    let live = true;
    api.gcsimAbsences().then((a) => { if (live) setAbsences(a); }).catch(() => { if (live) setAbsences(null); });
    return () => { live = false; };
  }, [dep]);
  return absences;
}

/** The sentence for one absent character. `tag`: the gcsim release in use. */
export function absenceText(t: Strings, lang: string, a: Absence, who: string, name: (k: string) => string, tag: string, fetchedAt: number): string {
  if (a.kind === "unknownToGcsim") return fill(t.abs_unknown, { name: who, tag });
  if (a.kind === "noRotation") return fill(t.abs_noRotation, { name: who, date: new Date(fetchedAt * 1000).toLocaleDateString(lang) });
  return fill(t.abs_missing, { name: who, who: a.missing.map(name).join(", ") });
}
