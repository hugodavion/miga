// UI strings. Game names (characters, weapons, sets) come from gamedata, not from here.
export type Lang = "fr" | "en";

const fr = {
  title: "M.I.G.A.",
  subtitle: "Analyse de compte, 100 % locale",
  disclaimer: "Projet de fan non officiel, non affilié à HoYoverse.",
  importButton: "Importer un export GOOD / Leyline (.json)",
  importing: "Import en cours…",
  source: "Source",
  characters: "Personnages",
  weapons: "Armes",
  artifacts: "Artefacts",
  equipped: "équipé(e)s",
  materials: "Matériaux",
  warnings: "Avertissements d'import",
  noWarnings: "Aucun avertissement.",
  colCharacter: "Personnage",
  colConstellation: "Const.",
  colWeapon: "Arme",
  colSets: "Sets équipés",
  none: "aucun(e)",
  error: "Erreur",
  privacy: "Le fichier est lu sur cette machine uniquement. UID, pseudo et signature ne sont jamais lus.",
};

const en: typeof fr = {
  title: "M.I.G.A.",
  subtitle: "Account analysis, 100% local",
  disclaimer: "Unofficial fan project, not affiliated with HoYoverse.",
  importButton: "Import a GOOD / Leyline export (.json)",
  importing: "Importing…",
  source: "Source",
  characters: "Characters",
  weapons: "Weapons",
  artifacts: "Artifacts",
  equipped: "equipped",
  materials: "Materials",
  warnings: "Import warnings",
  noWarnings: "No warnings.",
  colCharacter: "Character",
  colConstellation: "Cons.",
  colWeapon: "Weapon",
  colSets: "Equipped sets",
  none: "none",
  error: "Error",
  privacy: "The file is read on this machine only. UID, nickname and signature are never read.",
};

export const strings: Record<Lang, typeof fr> = { fr, en };
