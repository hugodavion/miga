import { forgetAdvice, useAnyAdviceRunning } from "./advice";
import { setPotentialMode, useAnalysisStore } from "./analysis_store";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, type AppUpdate, type GcsimRelease, type ImportView } from "./api";
import { fill, strings, type Lang } from "./i18n";
import { errorText, revealCurrentTab } from "./ui";
import { IconHome, IconRoster, IconTeams } from "./Icons";
import { Home } from "./pages/Home";
import { Roster } from "./pages/Roster";
import { Gcsim } from "./pages/Gcsim";
import { About } from "./About";

/** The app links the player's export (JSON) to gcsim: their account, their best
 *  teams (current & potential) as gcsim simulates them, and each character. */
export type Page = "home" | "gcsim" | "potential" | "roster";

const PAGES: { id: Page; icon: ReactNode }[] = [
  { id: "home", icon: <IconHome /> },
  { id: "gcsim", icon: <IconTeams /> },
  { id: "potential", icon: <IconTeams /> },
  { id: "roster", icon: <IconRoster /> },
];

/** Optional origin team/mode context when opening a character sheet from a team. */
export interface CharacterContext {
  entryId?: string;
  potential?: boolean;
}

/** Navigation shared by every page, so each action can propose the next step. */
export interface Nav {
  go: (p: Page) => void;
  openCharacter: (k: string, ctx?: CharacterContext) => void;
  /** Opens Current or Potential teams, optionally filtered on one character or team. */
  openTeams: (withCharacter?: string | null, entryId?: string | null, potential?: boolean) => void;
}

export function App() {
  const [lang, setLang] = useState<Lang>(() => (localStorage.getItem("lang") as Lang) || "en");
  const [page, setPageState] = useState<Page>(() => {
    const saved = sessionStorage.getItem("miga-page") as Page | null;
    return saved && PAGES.some((p) => p.id === saved) ? saved : "home";
  });
  const setPage = (p: Page) => {
    try { sessionStorage.setItem("miga-page", p); } catch { /* ignore */ }
    setPageState(p);
  };
  const [json, setJson] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<ImportView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [charCtx, setCharCtx] = useState<CharacterContext | null>(null);
  const [teamsWith, setTeamsWith] = useState<string | null>(null);
  const [teamsEntry, setTeamsEntry] = useState<string | null>(null);
  const t = strings[lang];
  const [aboutOpen, setAboutOpen] = useState(false);
  // Bumped when gcsim or the rotations change from the About box or update banner: the page reloads.
  const [epoch, setEpoch] = useState(0);
  const [gcsimUp, setGcsimUp] = useState<GcsimRelease | null>(null);
  const [upBusy, setUpBusy] = useState(false);
  const [appUp, setAppUp] = useState<AppUpdate | null>(null);
  const [appUpBusy, setAppUpBusy] = useState(false);
  const { busy: analysisBusy, busyPotential, progress: analysisProgress, epoch: analysisEpoch } = useAnalysisStore();
  const adviceBusy = useAnyAdviceRunning();
  useEffect(() => {
    if (!analysisBusy && !adviceBusy) return;
    const onUnload = (e: BeforeUnloadEvent) => { e.preventDefault(); e.returnValue = ""; };
    window.addEventListener("beforeunload", onUnload);
    return () => window.removeEventListener("beforeunload", onUnload);
  }, [analysisBusy, adviceBusy]);
  const [dragOver, setDragOver] = useState(false);
  const [importNotice, setImportNotice] = useState<string | null>(null);
  const [staleTabs, setStaleTabs] = useState<{ cur: boolean; pot: boolean }>({ cur: false, pot: false });
  const manualImport = useRef(false);
  const watchImportFile = useRef<string | null>(null);
  const dragDepth = useRef(0);
  const navRef = useRef<HTMLElement>(null);
  // The open tab stays fully visible when the menu has to scroll (narrow window).
  useEffect(() => revealCurrentTab(navRef.current), [page]);
  const reimportRef = useRef<HTMLInputElement>(null);

  const handleJsonText = (txt: string, watchedFileName?: string) => {
    let parsed: unknown;
    try {
      parsed = JSON.parse(txt);
    } catch {
      setError(strings[lang].drop_notJson);
      return;
    }
    if (!parsed || typeof parsed !== "object" || (parsed as { format?: unknown }).format !== "GOOD") {
      setError(strings[lang].drop_notGood);
      return;
    }
    manualImport.current = true;
    watchImportFile.current = watchedFileName ?? null;
    setJson(txt);
  };

  const handleJsonFile = (file: File | undefined) => {
    if (!file) return;
    if (!file.name.toLowerCase().endsWith(".json") && file.type && !file.type.includes("json") && !file.type.includes("text")) {
      setError(strings[lang].drop_notJson);
      return;
    }
    file.text().then(handleJsonText).catch(() => {});
  };

  useEffect(() => { localStorage.setItem("lang", lang); }, [lang]);
  useEffect(() => { api.loadAccount().then((j) => j && setJson(j)).catch(() => {}); }, []);
  // Listen for automatic GOOD JSON imports from the optional watched export folder.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    api.onWatchImport?.(({ fileName, json: txt }) => handleJsonText(txt, fileName))
      .then((fn) => { unlisten = fn; })
      .catch(() => {});
    return () => { unlisten?.(); };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // Silent startup check for a newer official gcsim release (never blocks or errors if offline).
  useEffect(() => {
    let live = true;
    api.gcsimStatus()
      .then((st) => st.installed ? api.gcsimLatest().then((lat) => live && lat.tag !== st.tag && setGcsimUp(lat)) : undefined)
      .catch(() => {});
    return () => { live = false; };
  }, [epoch]);
  // Silent startup check for a newer signed M.I.G.A. release (ignored if offline or unconfigured).
  useEffect(() => {
    let live = true;
    api.appUpdateCheck?.()
      .then((u) => { if (live && u) setAppUp(u); })
      .catch(() => {});
    return () => { live = false; };
  }, []);
  useEffect(() => {
    if (json === null) return;
    setBusy(true);
    setError(null);
    const wasManual = manualImport.current;
    api.importGood(json, lang)
      .then((v) => {
        forgetAdvice();
        setView(v);
        if (wasManual) {
          manualImport.current = false;
          const watchedName = watchImportFile.current;
          watchImportFile.current = null;
          setSelected(null);
          setCharCtx(null);
          setTeamsWith(null);
          setTeamsEntry(null);
          api.saveAccount(json).catch(() => {});
          try { localStorage.setItem("miga-imported-at", String(Math.floor(Date.now() / 1000))); } catch { /* ignore */ }
          setImportNotice(
            watchedName
              ? fill(strings[lang].wf_autoImported, { file: watchedName, n: v.summary.characters })
              : fill(strings[lang].import_ok, { n: v.summary.characters }),
          );
          setTimeout(() => setImportNotice(null), 4000);
        }
      })
      .catch((e) => {
        manualImport.current = false;
        setError(String(e));
      })
      .finally(() => setBusy(false));
  }, [json, lang, epoch]);

  useEffect(() => {
    if (!view) { setStaleTabs({ cur: false, pot: false }); return; }
    let live = true;
    Promise.all([
      api.gcsimAnalysis(false, false).catch(() => null),
      api.gcsimAnalysis(true, true).catch(() => null),
    ]).then(([cur, pot]) => {
      if (!live) return;
      setStaleTabs({ cur: !!cur && !cur.current, pot: !!pot && !pot.current });
    });
    return () => { live = false; };
  }, [view, epoch, analysisEpoch]);

  // Keyboard: 1–3 switch pages.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
      const i = Number(e.key) - 1;
      if (i >= 0 && i < PAGES.length) setPage(PAGES[i].id);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const goPage = (p: Page) => {
    setError(null);
    if (p === "gcsim") setPotentialMode(false);
    if (p === "potential") setPotentialMode(true);
    setPage(p);
  };
  const label = (p: Page) => t[`nav_${p}` as const];
  const nav: Nav = {
    go: goPage,
    openCharacter: (k, ctx) => { setSelected(k); setCharCtx(ctx ?? null); setPage("roster"); },
    openTeams: (k = null, entry = null, pot = false) => {
      setTeamsWith(k);
      setTeamsEntry(entry);
      goPage(pot ? "potential" : "gcsim");
    },
  };

  return (
    <div
      className="stage"
      onDragEnter={(e) => { e.preventDefault(); dragDepth.current += 1; setDragOver(true); }}
      onDragOver={(e) => { e.preventDefault(); }}
      onDragLeave={() => { dragDepth.current = Math.max(0, dragDepth.current - 1); if (dragDepth.current === 0) setDragOver(false); }}
      onDrop={(e) => {
        e.preventDefault();
        dragDepth.current = 0;
        setDragOver(false);
        const f = e.dataTransfer?.files?.[0];
        if (f) handleJsonFile(f);
      }}
    >
      <div className="sky" aria-hidden />
      {dragOver && (
        <div className="drop-overlay" aria-live="polite">
          <div className="drop-overlay-box">{t.drop_overlay}</div>
        </div>
      )}

      <header className="topbar">
        <button className="brand" onClick={() => setPage("home")}>
          <span className="brand-name">M<b>.</b>I<b>.</b>G<b>.</b>A<b>.</b></span>
        </button>

        <nav className="topnav" aria-label={t.navLabel} ref={navRef}>
          {PAGES.map((p, i) => {
            const isStale = (p.id === "gcsim" && staleTabs.cur) || (p.id === "potential" && staleTabs.pot);
            return (
              <button key={p.id} className={`topnav-item ${page === p.id ? "on" : ""}`} aria-current={page === p.id ? "page" : undefined}
                onClick={() => goPage(p.id)} title={`${label(p.id)} (${i + 1})${isStale ? ` · ${t.nav_stale}` : ""}`}>
                <span className="topnav-icon">{p.icon}</span>
                <span>{label(p.id)}</span>
                {isStale && <span className="nav-stale-dot" aria-label={t.nav_stale} />}
              </button>
            );
          })}
        </nav>

        <div className="topbar-right">
          {analysisBusy === "analyze" && page !== (busyPotential ? "potential" : "gcsim") && (
            <button className="btn ghost small nav-busy-pill" onClick={() => goPage(busyPotential ? "potential" : "gcsim")}>
              {analysisProgress
                ? fill(t.nav_analyzing, { done: analysisProgress.done, total: analysisProgress.total })
                : t.nav_analyzingBusy}
            </button>
          )}
          {view && (
            <>
              <input ref={reimportRef} type="file" accept=".json,application/json" style={{ display: "none" }}
                onChange={(e) => { handleJsonFile(e.target.files?.[0]); e.target.value = ""; }} />
              <button className="btn ghost small" onClick={() => reimportRef.current?.click()}>{t.nav_reimport}</button>
            </>
          )}
          <button className="btn ghost small" onClick={() => setAboutOpen(true)}>{t.ab_title}</button>
          <div className="segmented small-seg">
            <button className={lang === "fr" ? "on" : ""} onClick={() => setLang("fr")}>FR</button>
            <button className={lang === "en" ? "on" : ""} onClick={() => setLang("en")}>EN</button>
          </div>
        </div>
      </header>

      <main className="viewport" key={`${page}-${epoch}`}>
        {importNotice && (
          <div className="up-banner" role="status">
            <span className="small ok">{importNotice}</span>
            <button className="btn ghost small" onClick={() => setImportNotice(null)} aria-label={t.close}>×</button>
          </div>
        )}
        {error && page !== "home" && (
          <div className="up-banner" role="alert">
            <span className="small warn">{t.error} : {error}</span>
            <button className="btn ghost small" onClick={() => setError(null)} aria-label={t.close}>×</button>
          </div>
        )}
        {appUp && (
          <div className="up-banner" role="status">
            <span className="small">{fill(t.up_appBanner, { v: appUp.version })}</span>
            <div className="row" style={{ marginTop: 0, gap: 8 }}>
              <button className="btn small" disabled={appUpBusy} onClick={() => {
                setAppUpBusy(true);
                api.appUpdateInstall()
                  .catch((e) => setError(errorText(t, e)))
                  .finally(() => setAppUpBusy(false));
              }}>{appUpBusy ? t.up_appInstalling : t.up_appBannerBtn}</button>
              <button className="btn ghost small" disabled={appUpBusy} onClick={() => setAppUp(null)} aria-label={t.close}>×</button>
            </div>
          </div>
        )}
        {gcsimUp && (
          <div className="up-banner">
            <span className="small">{fill(t.up_banner, { tag: gcsimUp.tag })}</span>
            <div className="row" style={{ marginTop: 0, gap: 8 }}>
              <button className="btn small" disabled={upBusy} onClick={() => {
                setUpBusy(true);
                api.gcsimUpdate()
                  .then(() => api.kqmSync().catch(() => {}))
                  .then(() => { forgetAdvice(); setGcsimUp(null); setEpoch((e) => e + 1); })
                  .catch(() => {})
                  .finally(() => setUpBusy(false));
              }}>{upBusy ? t.up_bannerBusy : t.up_bannerBtn}</button>
              <button className="btn ghost small" disabled={upBusy} onClick={() => setGcsimUp(null)} aria-label={t.close}>×</button>
            </div>
          </div>
        )}
        <div className="page-enter" key={page}>
          <div className="page-header">
            <span className="page-eyebrow">M.I.G.A. · {page === "home" ? "GENSHIN IMPACT" : page === "gcsim" ? "GCSIM · ACTUEL" : page === "potential" ? "GCSIM · POTENTIEL" : "ROSTER"}</span>
            <h1 className="page-title">{label(page)}</h1>
          </div>
          {page === "home" && (
            <Home t={t} lang={lang} view={view} busy={busy} error={error} onFile={handleJsonText} nav={nav}
              onForget={() => {
                api.forgetAccount().finally(() => {
                  forgetAdvice();
                  try { localStorage.removeItem("miga-imported-at"); } catch { /* ignore */ }
                  setView(null);
                  setJson(null);
                  setSelected(null);
                  setCharCtx(null);
                  setTeamsWith(null);
                  setTeamsEntry(null);
                });
              }} />
          )}
          {page === "gcsim" && <Gcsim t={t} lang={lang} view={view} withCharacter={teamsWith} entryId={teamsEntry} potential={false} nav={nav} />}
          {page === "potential" && <Gcsim t={t} lang={lang} view={view} withCharacter={teamsWith} entryId={teamsEntry} potential={true} nav={nav} />}
          {page === "roster" && <Roster t={t} lang={lang} view={view} selected={selected} setSelected={(k) => { setSelected(k); if (!k) setCharCtx(null); }} charCtx={charCtx} clearCharCtx={() => setCharCtx(null)} nav={nav} />}
          <p className="disclaimer">{t.disclaimer}</p>
        </div>
      </main>

      {aboutOpen && <About t={t} lang={lang} onClose={() => setAboutOpen(false)} onChanged={() => { forgetAdvice(); setEpoch((e) => e + 1); }} onImportJson={handleJsonText} />}
    </div>
  );
}
