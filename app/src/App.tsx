import { useEffect, useMemo, useState } from "react";
import { api, type ImportView } from "./api";
import { strings, type Lang } from "./i18n";
import { Account } from "./pages/Account";
import { Artifacts } from "./pages/Artifacts";
import { Characters } from "./pages/Characters";
import { Reactions } from "./pages/Reactions";
import { Soon } from "./pages/Soon";
import { Weapons } from "./pages/Weapons";

type Page = "account" | "characters" | "weapons" | "artifacts" | "reactions" | "wishes" | "simulator";
const PAGES: { id: Page; ready: boolean }[] = [
  { id: "account", ready: true },
  { id: "characters", ready: true },
  { id: "weapons", ready: true },
  { id: "artifacts", ready: true },
  { id: "reactions", ready: true },
  { id: "wishes", ready: false },
  { id: "simulator", ready: false },
];

export function App() {
  const [lang, setLang] = useState<Lang>("fr");
  const [page, setPage] = useState<Page>("account");
  const [json, setJson] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<ImportView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const t = strings[lang];

  // Re-run import when the file or the language changes (names are localized in Rust).
  useEffect(() => {
    if (json === null) return;
    setBusy(true);
    setError(null);
    api.importGood(json, lang)
      .then(setView)
      .catch((e) => { setView(null); setError(String(e)); })
      .finally(() => setBusy(false));
  }, [json, lang]);

  // Owned characters → constellation, owned weapons → best refinement.
  const ownedChars = useMemo(
    () => new Map(view?.audit.characters.map((c) => [c.key, c.constellation]) ?? []), [view]);
  const ownedWeapons = useMemo(() => {
    const m = new Map<string, number>();
    for (const c of view?.audit.characters ?? []) if (c.weapon) m.set(c.weapon.key, Math.max(m.get(c.weapon.key) ?? 0, c.weapon.refinement));
    for (const w of view?.audit.spareWeapons ?? []) m.set(w.key, Math.max(m.get(w.key) ?? 0, w.bestRefinement));
    return m;
  }, [view]);

  const label = (p: Page) => t[`nav_${p}` as const];

  return (
    <div className="shell">
      <nav className="sidebar">
        <div className="brand">
          <div className="logo">M</div>
          <div>
            <div className="brand-name">{t.title}</div>
            <div className="brand-sub">{t.subtitle}</div>
          </div>
        </div>
        {PAGES.map((p) => (
          <button key={p.id} className={page === p.id ? "nav on" : "nav"} onClick={() => setPage(p.id)}>
            {label(p.id)} {!p.ready && <span className="badge">{t.soon}</span>}
          </button>
        ))}
        <div className="spacer" />
        <select value={lang} onChange={(e) => setLang(e.target.value as Lang)} aria-label="Language">
          <option value="fr">Français</option>
          <option value="en">English</option>
        </select>
        <p className="disclaimer">{t.disclaimer}</p>
      </nav>

      <main className="content">
        <h1 className="page-title">{label(page)}</h1>
        {page === "account" && <Account t={t} view={view} busy={busy} error={error} onFile={setJson} />}
        {page === "characters" && <Characters t={t} lang={lang} owned={ownedChars} />}
        {page === "weapons" && <Weapons t={t} lang={lang} owned={ownedWeapons} />}
        {page === "artifacts" && <Artifacts t={t} lang={lang} />}
        {page === "reactions" && <Reactions t={t} />}
        {(page === "wishes" || page === "simulator") && <Soon t={t} title={label(page)} />}
      </main>
    </div>
  );
}
