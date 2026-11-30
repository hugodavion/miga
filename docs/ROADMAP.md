# Feuille de route

_Mise à jour : 2026-11-30. Le plan, la règle « certain ou rien » et les critères sont dans `PLAN.md` ; les tâches détaillées dans `TODO.md` ; l'état dans `PROGRESS.md` ; les choix dans `DECISIONS.md`._

## Cap
M.I.G.A. relie l'export JSON du joueur à gcsim et traduit les résultats. Tout ce qui est affiché vient du JSON, de gcsim (comme mesure), des configurations publiées par la communauté ou des données officielles du jeu. Rien d'autre.

## Phases, dans l'ordre
1. **gcsim dans l'appli** — fait (classement de toutes les rotations publiées jouables).
2. **Confiance** — stats finales venues de gcsim (fait) ; vérification sur d'autres comptes.
3. **Extraction du compte par lecture réseau** — étude et risques d'abord ; module séparé, désactivé par défaut, lecture seule.
4. **Optimiseur** — armes, artefacts, sets, paires d'Abîme : chaque conseil est un écart mesuré par gcsim.
5. **Progression** — que monter ensuite, avec le gain gcsim mesuré.
6. **Vœux** — seulement avec une source certaine.
7. **Mises à jour** — données du jeu, gcsim, configurations publiées.

## En place
Import GOOD/Leyline et compte mémorisé · Accueil (état du compte, meilleures équipes, à faire) · Mes équipes (classement gcsim, mesures) · Mes personnages (export + stats gcsim) · thème Itto · pont gcsim (`crates/miga-gcsim`).
