import { useState } from "react";
import type { Lang, Strings } from "../i18n";
import { Artifacts } from "./Artifacts";
import { Reactions } from "./Reactions";
import { Weapons } from "./Weapons";

type Tab = "weapons" | "sets" | "reactions";

export function Library({ t, lang, ownedWeapons }: { t: Strings; lang: Lang; ownedWeapons: Map<string, number> }) {
  const [tab, setTab] = useState<Tab>("weapons");
  return (
    <>
      <div className="segmented lib-tabs">
        <button className={tab === "weapons" ? "on" : ""} onClick={() => setTab("weapons")}>{t.lib_weapons}</button>
        <button className={tab === "sets" ? "on" : ""} onClick={() => setTab("sets")}>{t.lib_sets}</button>
        <button className={tab === "reactions" ? "on" : ""} onClick={() => setTab("reactions")}>{t.lib_reactions}</button>
      </div>
      {tab === "weapons" && <Weapons t={t} lang={lang} owned={ownedWeapons} />}
      {tab === "sets" && <Artifacts t={t} lang={lang} />}
      {tab === "reactions" && <Reactions t={t} />}
    </>
  );
}
