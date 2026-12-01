# Avancement

_Dernière mise à jour : 2026-12-01. L'historique détaillé est dans git ; les choix et leurs
raisons dans `DECISIONS.md` ; ce qui reste dans `TODO.md`._

## En bref
M.I.G.A. relie l'export JSON du joueur (GOOD / Leyline) à gcsim et traduit les résultats.
Tout chiffre de combat ou de stats vient de gcsim, affiché comme mesure avec son nombre de
combats et sa version ; règle « certain ou rien » (`PLAN.md`).

## Chemin parcouru
- 2026-11-27 → 11-29 : import du compte, puis un moteur de dégâts maison. Sur un cas réel
  il donnait 4 fois le DPS de gcsim : abandonné (2026-11-29) au profit de gcsim.
- 2026-11-29 : pont vers gcsim (version épinglée, empreinte vérifiée) et base de rotations
  KQM. Relancées telles quelles, 5 configurations publiées redonnent le DPS publié à 0,06 %
  près.
- 2026-11-30 : recentrage « JSON + gcsim » (3 écrans), suppression du moteur, de
  l'encyclopédie et des Vœux ; thème Itto validé sur maquettes.
- 2026-12-01 : liste `TODO.md` mise en œuvre (sections 1 à 7, sauf ce qui attend le joueur).

## Ce que fait l'appli
- **Import** : GOOD v1 à v3 et Leyline, corrections signalées (doublons, bornes, clés
  inconnues…), UID, pseudo et signature jamais lus.
- **Analyse** : chaque rotation publiée que le joueur peut jouer, rejouée avec ses builds
  (30 combats par variante, les meilleures confirmées à 1 000), classée par nombre de cibles ;
  mesures réutilisées tant que la configuration ne change pas ; annulable.
- **Détail d'une équipe** : mesures gcsim (réactions, dégâts amplifiés, éléments, auras,
  attentes), configuration gcsim visible, comparaison avec une autre équipe, et tests mesurés :
  meilleure arme possédée, artefacts pièce par pièce, sets complets (4 pièces et 2 + 2),
  progression (aptitude +1, niveau 90).
- **Accueil** : état du compte tel qu'exporté, premier lancement guidé, meilleure équipe et
  top 5, paires pour les Profondeurs spiralées, ce que gcsim ne sait pas encore simuler.
- **Fiche personnage** : export tel quel, stats finales selon gcsim, test d'armes dans sa
  meilleure équipe.
- **Mises à jour** (« À propos ») : rotations, nouvelle version de gcsim contrôlée sur un
  combat de référence, appli signée (à activer, `RELEASING.md`).

## Mesures sur le compte de test (meilleure équipe : Neuvillette, Furina, Skirk, Escoffier)
- Analyse : 113 équipes classées ; meilleure 106 251 DPS (30 combats), relance sans
  changement en 0 s.
- Armes : Condamneur R1 pour Mavuika, +3 010 ± 286 DPS dans son équipe.
- Artefacts pièce par pièce : +6 124 DPS avec 4 pièces.
- Sets : Skirk en Ancien rituel royal (2) + Preuve écarlate (2), +9 716 ± 187 DPS ;
  2 211 builds en 124 s.
- Pourquoi ? (Skirk / Furina / Xingqiu / Escoffier) : Lance de Favonius sur Escoffier,
  +29 869 DPS ; attente d'énergie 25,8 s → 1 s par combat, Recharge 131 % → 162 %.

## Vérifications
- Tests : `cargo test --workspace` (Rust) et `cd app && npm test` (19 tests d'interface) ;
  clippy sans avertissement.
- Interface vérifiée dans l'aperçu local (`app/preview.html`, données du compte de test hors
  dépôt) et à la taille minimale 1000 × 640, en français et en anglais.

## À vérifier
- Parcours complet dans l'appli installée, à la main (TODO 1.1).
- Stats finales gcsim comparées à celles du jeu sur quelques personnages (TODO 1.3).
- Armes et sets de `gamedata/released.json` : pas encore passés en revue (seule la liste des
  personnages l'a été).
- Manekin / Manekina : absents de Genshin Optimizer ; nature à instruire.

## Commandes
- Tests : `cargo test --workspace` et `cd app && npm test`
- Développement : `cd app && npx tauri dev`
- Build : `cd app && npx tauri build` ; publication signée : `docs/RELEASING.md`
