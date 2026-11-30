# Plan directeur de M.I.G.A. (refondu le 2026-11-30)

## But
M.I.G.A. relie le compte Genshin Impact du joueur (son export JSON) à gcsim, le simulateur de combat de la communauté. Il lit le compte, le fait simuler par gcsim et traduit les résultats pour que le joueur sache, sans effort, quoi faire pour optimiser ses équipes et ses dégâts. M.I.G.A. n'est qu'un interprète et un liant : il ne calcule aucun chiffre de combat lui-même.

## Règle « certain ou rien » (non négociable)
Chaque fonction repose sur une source exacte, sinon elle n'est pas faite.
| Ce qu'on affiche | Seule source admise |
|---|---|
| Ce que possède le joueur (personnages, niveaux, aptitudes, armes, artefacts et leurs sous-stats, Abîme, Théâtre, résine, expéditions…) | L'export JSON, tel quel |
| Stats finales, DPS, part de chaque personnage, réactions, temps sous chaque aura, attentes (énergie, temps de recharge) | gcsim, affiché comme mesure (nombre de combats, version) |
| Rotations d'équipe | Configurations publiées par la communauté (KQM Sim Database), avec leur auteur |
| Noms, textes, éléments, raretés ; valeur d'une stat principale d'artefact (l'export ne la donne pas, gcsim en a besoin) | Données officielles du jeu (Genshin Optimizer, commit épinglé), vocabulaire officiel FR/EN |

Interdit : étiquette, seuil, score ou heuristique maison (ex. « but d'équipe » déduit, « crit value », estimation de résine), formules de dégâts maison, toute donnée inventée. gcsim est lancé comme programme officiel séparé, téléchargé avec l'accord du joueur, version et empreinte vérifiées ; jamais lié ni copié (AGPL). Rien du compte de test dans le dépôt.

## L'appli aujourd'hui (3 écrans)
- **Accueil** : état du compte tel qu'exporté, meilleure équipe et top 5 gcsim, à faire (faits du JSON), personnages à équiper pour débloquer des équipes, équipes enregistrées en jeu avec leur DPS gcsim quand une rotation publiée existe.
- **Mes équipes** : toutes les rotations publiées que le joueur peut jouer, rejouées par gcsim avec ses builds, classées par son DPS ; mesures gcsim de chaque équipe ; écart avec les builds de l'auteur ; simulation précise (1 000 combats).
- **Mes personnages** : chaque personnage tel qu'exporté (niveau, aptitudes, arme, artefacts) et ses stats finales selon gcsim ; textes officiels du jeu.

## Phases
### Phase 1 — gcsim dans l'appli (faite)
Gestionnaire gcsim, configurations publiées, builds du joueur, classement. Critère atteint : configurations publiées reproduites à 0,06 % près.

### Phase 2 — Confiance (faite pour les stats)
Les stats finales affichées sont celles de gcsim (plus de calcul maison). Reste : vérifier sur plusieurs comptes que chaque personnage géré par gcsim donne ses stats ; lister ceux que gcsim ne connaît pas encore (ex. Vesna en v2.50.0).

### Phase 3 — Extraction du compte par lecture réseau (comme Teyvat.me)
Étude des risques présentée au joueur avant toute ligne de code ; module séparé, désactivé par défaut, consentement explicite, lecture seule ; produit un JSON GOOD complet. Critère : le JSON extrait égale l'export de référence.

### Phase 4 — Optimiseur (gcsim seulement)
Tout conseil est un écart mesuré par gcsim entre deux configurations du joueur : autre arme possédée, autre répartition d'artefacts possédés, autres sets, paires d'équipes pour l'Abîme (sans personnage commun). Tri à 30–50 combats, confirmation à 1 000. Aucun poids ni score maison.

### Phase 5 — Progression
Ce qu'il faut monter ensuite (niveau, aptitudes, arme) avec le gain gcsim mesuré pour chaque option. Le coût en ressources n'est ajouté que s'il a une source certaine.

### Phase 6 — Vœux (seulement avec une source certaine)
Valeur d'un personnage ou d'une constellation sur le compte : gain gcsim mesuré. Probabilités et pity : seulement à partir des règles officielles publiées. Pas d'onglet tant que ce n'est pas faisable de façon certaine.

### Phase 7 — Mises à jour
Bouton « Mettre à jour » : données du jeu, version de gcsim, configurations publiées, avec la version affichée.
