import { useEffect, useMemo, useState, type ReactNode } from "react";
import { api, type ImportView } from "./api";
import { strings, type Lang } from "./i18n";
import { IconChevron, IconHome, IconLibrary, IconRoster, IconSimulator, IconTeams, IconWishes } from "./Icons";
import { Home } from "./pages/Home";
import { Library } from "./pages/Library";
import { Roster } from "./pages/Roster";
import { Simulator } from "./pages/Simulator";
import { Teams } from "./pages/Teams";
import type { ReactionMode } from "./api";

type Page = "home" | "roster" | "teams" | "simulator" | "wishes" | "library";
const PAGES: { id: Page; icon: ReactNode }[] = [
  { id: "home", icon: <IconHome /> },
  { id: "roster", icon: <IconRoster /> },
  { id: "teams", icon: <IconTeams /> },
  { id: "simulator", icon: <IconSimulator /> },
  { id: "wishes", icon: <IconWishes /> },
  { id: "library", icon: <IconLibrary /> },
];
const SOON: Page[] = ["wishes"];

export function App() {
  const [lang, setLang] = useState<Lang>(() => (localStorage.getItem("lang") as Lang) || "fr");
  const [page, setPage] = useState<Page>("home");
  const [dockOpen, setDockOpen] = useState(false);
  const [json, setJson] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<ImportView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [simTeam, setSimTeam] = useState<{ team: string[]; reactions: Record<string, ReactionMode> } | null>(null);
  const t = strings[lang];

  useEffect(() => { localStorage.setItem("lang", lang); }, [lang]);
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

  // Keyboard: 1–6 switch pages, Escape closes the dock.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === "INPUT" || (e.target as HTMLElement)?.tagName === "SELECT") return;
      const i = Number(e.key) - 1;
      if (i >= 0 && i < PAGES.length) { setPage(PAGES[i].id); setDockOpen(false); }
      if (e.key === "Escape") setDockOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const ownedWeapons = useMemo(() => {
    const m = new Map<string, number>();
    for (const c of view?.audit.characters ?? []) if (c.weapon) m.set(c.weapon.key, Math.max(m.get(c.weapon.key) ?? 0, c.weapon.refinement));
    for (const w of view?.audit.spareWeapons ?? []) m.set(w.key, Math.max(m.get(w.key) ?? 0, w.bestRefinement));
    return m;
  }, [view]);

  const label = (p: Page) => t[`nav_${p}` as const];
  const go = (p: Page) => { setPage(p); setDockOpen(false); };
  const openCharacter = (k: string) => { setSelected(k); go("roster"); };
  const current = PAGES.find((p) => p.id === page)!;

  return (
    <div className="stage">
      <div className="sky" aria-hidden />
      <header className="topbar">
        <div className="brand">
          <span className="logo" aria-hidden>M</span>
          <span className="brand-name">{t.title}</span>
        </div>
        <h1 className="page-title">{label(page)}</h1>
        <div className="topbar-right">
          <div className="segmented small-seg">
            <button className={lang === "fr" ? "on" : ""} onClick={() => setLang("fr")}>FR</button>
            <button className={lang === "en" ? "on" : ""} onClick={() => setLang("en")}>EN</button>
          </div>
        </div>
      </header>

      <main className="viewport" onClick={() => dockOpen && setDockOpen(false)}>
        {page === "home" && (
          <Home t={t} lang={lang} view={view} busy={busy} error={error} onFile={setJson} openCharacter={openCharacter}
            onForget={() => { api.forgetAccount().finally(() => { setView(null); setJson(null); }); }} />
        )}
        {page === "roster" && <Roster t={t} lang={lang} view={view} selected={selected} setSelected={setSelected} onCompare={(k) => { setSelected(k); go("simulator"); }} />}
        {page === "teams" && <Teams t={t} lang={lang} view={view} onCompare={(k, team, reactions) => { setSelected(k); setSimTeam({ team, reactions }); go("simulator"); }} />}
        {page === "simulator" && <Simulator t={t} lang={lang} view={view} character={selected} setCharacter={setSelected} teamContext={simTeam} setTeamContext={setSimTeam} />}
        {page === "library" && <Library t={t} lang={lang} ownedWeapons={ownedWeapons} />}
        {page === "wishes" && <div className="empty-state"><p>{t.wish_soon}</p></div>}
        <p className="disclaimer">{t.disclaimer}</p>
      </main>

      <nav className={`dock ${dockOpen ? "open" : ""}`} onMouseLeave={() => setDockOpen(false)}>
        {!dockOpen ? (
          <button className="dock-current" onClick={() => setDockOpen(true)} onMouseEnter={() => setDockOpen(true)}>
            {current.icon}
            <span>{label(page)}</span>
            <IconChevron up />
          </button>
        ) : (
          <div className="dock-items">
            {PAGES.map((p, i) => (
              <button key={p.id} className={`dock-item ${page === p.id ? "on" : ""}`} onClick={() => go(p.id)}>
                <span className="dock-icon">{p.icon}</span>
                <span className="dock-label">{label(p.id)}</span>
                <span className="dock-key">{SOON.includes(p.id) ? t.soon : i + 1}</span>
              </button>
            ))}
          </div>
        )}
      </nav>
    </div>
  );
}
