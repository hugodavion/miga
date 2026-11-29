# Feuille de route

_Mise à jour : 2026-11-29. Le plan complet, ses principes et ses critères de sortie sont dans `PLAN.md` ; l'état détaillé dans `PROGRESS.md` ; les choix dans `DECISIONS.md`._

## Cap
gcsim (simulateur de la communauté) est la référence de tout chiffre de combat fiable ; M.I.G.A. lit le compte, écrit les simulations, et transforme les résultats en conseils. Le moteur maison devient un pré-trieur marqué « estimation ».

## Phases, dans l'ordre
1. **gcsim dans l'appli** — gestionnaire (téléchargement officiel avec accord, version épinglée), configuration depuis le compte (fait), bibliothèque de rotations publiées (KQM Sim Database), écran « Simuler avec gcsim ». Sortie : reproduire 3 résultats publiés.
2. **Confiance** — stats comparées à gcsim et à la fiche en jeu, moteur maison étalonné, chaque chiffre avec sa nature (gcsim / validé / estimation), écrans non validés marqués.
3. **Extraction du compte par lecture réseau** (comme Teyvat.me) — étude et risques présentés d'abord ; module séparé, désactivé par défaut, lecture seule ; historique des vœux par le cache du jeu.
4. **Optimiseur** — équipes (communauté + règles), artefacts de l'inventaire, armes, sets ; Abîme (deux équipes), Théâtre ; pré-tri maison, confirmation gcsim, gain chiffré par conseil.
5. **Progression et farm** — gain par résine, matériaux, domaines.
6. **Vœux** — probabilités, valeur d'un tirage sur le compte (gcsim).
7. **Mises à jour** — données, gcsim, rotations.

## Déjà en place (conservé)
Import GOOD et compte mémorisé · données de jeu FR/EN et vocabulaire officiel · audit « À faire » · interface plein écran (dock, assistant) · pont gcsim (`crates/miga-gcsim`) · moteur maison couches 1 à 7 : stats, réactions, buffs, rotations, chronologie image par image, jauge élémentaire (désormais « estimation »).
