> **Archivé le 2026-11-30.** La matrice de dégâts maison décrite ici a été abandonnée au profit de gcsim (voir `docs/PLAN.md`) et son code retiré du projet (il reste dans l'historique git, commit 9b0c2ba et antérieurs). 

# Moteur de chronologie (couche 7)

_But : la matrice de dégâts exacte, coup par coup, selon la méthode des simulateurs de la communauté (simulation image par image, 60 images/s) et la formule de dégâts commune (KQM, gcsim, NGA/Bilibili)._

## Principe
- Chaque **instance de dégâts** est datée (image) : un coup « ×2 » = deux instances, chacune à son image.
- Chaque **condition** des données (nom d'état de Genshin Optimizer : `burstFanfare`, `a4SkillBurstHit`, `skillSong`…) a des **fenêtres** [début, fin) et une valeur (on/off, cumuls, état d'une liste). Une condition déclarée est **désactivée hors de ses fenêtres**.
- Les **buffs limités** (N déclenchements, au plus un toutes les X images) sont consommés dans l'ordre des coups.
- Chaque instance est calculée avec l'état exact de son image, par les mêmes formules que le reste du moteur (`state.rs` : les conditions consultent l'état installé avant les hypothèses globales). Un état distinct = une évaluation, mise en cache.
- Ce que la chronologie ne nomme pas garde l'hypothèse globale et est listé (`Matrix::assumed`) : rien n'est caché.

## Ce qui reste hors du hasard du jeu
- CRIT en espérance (comme toute la communauté) ; l'ennemi est supposé touché par chaque coup (pas de position).

## Données nécessaires (toutes sourcées, faits chiffrés seulement)
1. **Images des actions** : images de chaque coup depuis le début de l'action, durée avant l'action suivante (annulations), temps de recharge du changement de personnage. Source : gcsim (faits cités), à défaut mesures publiées (KQM).
2. **Fenêtres des buffs** : durée de chaque état (tables et textes du jeu), déclencheur (compétence, déchaînement, coup).
3. **Invocations** : `gamedata/manual/mechanics.json` (déjà en place, 12 invocations).
4. **PV de l'équipe** (Fanfare de Furina, consommation des membres du salon, soins) : modèle de PV à ajouter.
5. **Jauge élémentaire et temps de recharge d'application** : pour les réactions réellement déclenchées (équipes à réactions).

## Étapes
1. ✅ Noyau : instances datées, fenêtres, buffs limités, matrice, cache d'états (tests).
2. ✅ Images des actions pour tous les personnages (`frames.json`, `actions.json`) et **compilateur de notation** générique (`compile.rs`). Couverture automatique : attaques normales 103/114, chargées 65, ruée 95, compétences 28, déchaînements 35 ; le reste est listé avec la raison. Vodyanitsa : aucune image publiée.
2b. Compléter les compétences et déchaînements (plusieurs coups, constantes nommées différemment) et trancher les 11 désaccords « ×N ».
3. ✅ Langage de règles générique (`gamedata/windows.json`) : « au lancement » (compétence, déchaînement, l'un ou l'autre, dans un état), « à chaque coup » (types de coups, invocations comprises), buffs limités. Appliqué par le compilateur pour toute équipe. Durées citées du texte du jeu ou lues dans les tables (par nom de paramètre).
3b. Couverture des règles : 7 sur 498 conditions (dérivation automatique stricte + règles manuelles citées). Le reste garde l'hypothèse globale et est listé. À compléter par lots, personnage par personnage (jamais équipe par équipe) ; armes et sets : règles « porteur » à ajouter. Modèle de PV pour la Fanfare.
4. Rotation Skirk en chronologie, comparaison avec le modèle actuel.
5. ✅ Moteur de jauge (auras, décroissance, réactions publiées, ICD) et données d'ICD par attaque (`icd.json`). ✅ Branché sur la chronologie (option `gauge`) : chaque coup porte son application (élément, unités, groupe d'ICD) ; la matrice décide l'ICD, la réaction réelle (Vaporisation/Fonte appliquées à ce coup seulement) et ajoute les réactions transformatives (Surcharge, Supraconduction, Dispersion, Électrocution) comme coups séparés, limités par l'ICD de dégâts de réaction. Ce qui ne peut pas être décidé est listé (`gaugeNotes`). À faire : réactions Dendro et Gel dès qu'une source publie leurs règles ; Dispersion qui réapplique l'élément (plusieurs ennemis).
6. Déclencheurs (Yelan, Xingqiu, Raiden, Nahida…), extension aux autres personnages.
