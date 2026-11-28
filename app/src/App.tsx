import { useEffect, useMemo, useState } from "react";
import { api, type ImportView } from "./api";
import { strings, type Lang } from "./i18n";
import { Home } from "./pages/Home";
import { Library } from "./pages/Library";
import { Roster } from "./pages/Roster";
import { Simulator } from "./pages/Simulator";

type Page = "home" | "roster" | "simulator" | "wishes" | "library";
const PAGES: Page[] = ["home", "roster", "simulator", "wishes", "library"];
const SOON: Page[] = ["wishes"];

export function App() {
  const [lang, setLang] = useState<Lang>(() => (localStorage.getItem("lang") as Lang) || "fr");
  const [page, setPage] = useState<Page>("home");
  const [json, setJson] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<ImportView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const t = strings[lang];

  useEffect(() => { localStorage.setItem("lang", lang); }, [lang]);
  // Reopen the last imported account.
  useEffect(() => { api.loadAccount().then((j) => j && setJson(j)).catch(() => {}); }, []);

  useEffect(() => {
    if (json === null) return;
    setBusy(true);
    setError(null);
    api.importGood(json, lang)
      .then((v) => { setView(v); api.saveAccount(json).catch(() => {}); })
      .catch((e) => { setView(null); setError(String(e)); })
      .finally(() => setBusy(false));
  }, [json, lang]);

  const ownedWeapons = useMemo(() => {
    const m = new Map<string, number>();
    for (const c of view?.audit.characters ?? []) if (c.weapon) m.set(c.weapon.key, Math.max(m.get(c.weapon.key) ?? 0, c.weapon.refinement));
    for (const w of view?.audit.spareWeapons ?? []) m.set(w.key, Math.max(m.get(w.key) ?? 0, w.bestRefinement));
    return m;
  }, [view]);

  const label = (p: Page) => t[`nav_${p}` as const];
  const openCharacter = (k: string) => { setSelected(k); setPage("roster"); };

  return (
    <div className="shell">
      <nav className="sidebar">
        <div className="brand">
          <div className="logo" aria-hidden>M</div>
          <div className="brand-name">{t.title}</div>
        </div>
        {PAGES.map((p) => (
          <button key={p} className={page === p ? "nav on" : "nav"} onClick={() => setPage(p)}>
            <span className={`nav-mark m-${p}`} aria-hidden />
            {label(p)}
            {SOON.includes(p) && <span className="badge">{t.soon}</span>}
          </button>
        ))}
        <div className="spacer" />
        <div className="segmented small-seg">
          <button className={lang === "fr" ? "on" : ""} onClick={() => setLang("fr")}>FR</button>
          <button className={lang === "en" ? "on" : ""} onClick={() => setLang("en")}>EN</button>
        </div>
        <p className="disclaimer">{t.disclaimer}</p>
      </nav>

      <main className="content">
        {page !== "home" && <h1 className="page-title">{label(page)}</h1>}
        {page === "home" && (
          <Home t={t} lang={lang} view={view} busy={busy} error={error} onFile={setJson} openCharacter={openCharacter}
            onForget={() => { api.forgetAccount().finally(() => { setView(null); setJson(null); }); }} />
        )}
        {page === "roster" && <Roster t={t} lang={lang} view={view} selected={selected} setSelected={setSelected} onCompare={(k) => { setSelected(k); setPage("simulator"); }} />}
        {page === "library" && <Library t={t} lang={lang} ownedWeapons={ownedWeapons} />}
        {page === "simulator" && <Simulator t={t} lang={lang} view={view} character={selected} setCharacter={setSelected} />}
        {page === "wishes" && <section className="glass soon"><p>{t.wish_soon}</p></section>}
      </main>
    </div>
  );
}
