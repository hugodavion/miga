# Feuille de route

_Mise à jour : 2026-11-29. Le plan complet, ses principes et ses critères de sortie sont dans `PLAN.md` ; l'état détaillé dans `PROGRESS.md` ; les choix dans `DECISIONS.md`._

## Cap
gcsim (simulateur de la communauté) est la référence de tout chiffre de combat fiable ; M.I.G.A. lit le compte (JSON), écrit les simulations gcsim, et transforme les résultats en conseils. La matrice de dégâts maison est abandonnée (tri et confirmation par gcsim ; artefacts par poids de stats mesurés par gcsim) ; seules les stats finales sont gardées, vérifiées contre gcsim.

## Phases, dans l'ordre
1. **gcsim dans l'appli** — gestionnaire (téléchargement officiel avec accord, version épinglée), configuration depuis le compte (fait), bibliothèque de rotations publiées (KQM Sim Database), écran « Simuler avec gcsim ». Sortie : reproduire 3 résultats publiés.
2. **Confiance** — stats comparées à gcsim et à la fiche en jeu, écrans de la matrice maison remplacés par gcsim, chaque chiffre avec sa nature (gcsim / validé / estimation), écrans non validés marqués.
3. **Extraction du compte par lecture réseau** (comme Teyvat.me) — étude et risques présentés d'abord ; module séparé, désactivé par défaut, lecture seule ; historique des vœux par le cache du jeu.
4. **Optimiseur** — équipes (communauté + règles), artefacts de l'inventaire, armes, sets ; Abîme (deux équipes), Théâtre ; tri gcsim (50 combats), confirmation gcsim (1 000), artefacts par poids de stats gcsim, gain chiffré par conseil.
5. **Progression et farm** — gain par résine, matériaux, domaines.
6. **Vœux** — probabilités, valeur d'un tirage sur le compte (gcsim).
7. **Mises à jour** — données, gcsim, rotations.

## Déjà en place (conservé)
Import GOOD et compte mémorisé · données de jeu FR/EN et vocabulaire officiel · audit « À faire » · interface plein écran (dock, assistant) · pont gcsim (`crates/miga-gcsim`) · stats finales (couche 1, à vérifier contre gcsim). Matrice de dégâts maison (couches 2 à 7) gelée : plus développée, écrans marqués « estimation » jusqu'à leur remplacement par gcsim.
