# Plan directeur de M.I.G.A. (refondu le 2026-11-29)

## But
Reconstruire le compte Genshin Impact du joueur tel qu'il est, puis lui dire précisément quoi faire pour être le plus fort possible — équipes, équipement, artefacts, progression, farm, vœux — avec des chiffres fiables, automatiquement, à partir de son compte.

## Constat qui fonde ce plan
- Le moteur de dégâts maison (couches 1 à 7) donne des chiffres faux en absolu : sur l'équipe Skirk / Furina / Escoffier du compte de test, 74 160 DPS contre 18 527 pour gcsim (énergie, temps de recharge et durées de buffs ignorés ou supposés). Les tests vérifiaient la cohérence interne, pas la justesse.
- gcsim est le simulateur de référence de la communauté ; il se pilote depuis M.I.G.A. (pont `crates/miga-gcsim`, essai réussi avec le gcsim officiel v2.50.0).
- Aucun outil public ne fait tout automatiquement à partir du compte (recherche du 2026-11-29) : Genshin Optimizer, gcsim, paimon.moe, Irminsul, Teyvat.me couvrent chacun une partie ; le projet le plus proche (ComeGalletas/genshin_optimizer) est piloté pas à pas par une IA, sans extraction ni vœux.

## Principes (non négociables)
1. **gcsim est la référence** pour tout chiffre de combat affiché comme fiable. Il est lancé comme programme séparé, officiel, téléchargé au premier usage avec l'accord du joueur, version et empreinte vérifiées ; jamais lié ni copié (AGPL).
2. **Chaque chiffre affiche sa nature** : « gcsim », « validé » (reproduit une référence), ou « estimation ». Rien d'autre n'est présenté comme exact.
3. **Validation avant affichage** : une fonction n'est montrée comme fiable que si elle reproduit des chiffres de référence (fiche en jeu, mannequin, gcsim, calculs publiés).
4. **Sources partout** ; vocabulaire officiel FR/EN ; aucune invention ; rien du compte de test dans le dépôt.
5. **Le moteur maison devient un pré-trieur** : rapide pour classer des milliers de combinaisons, étalonné sur gcsim, écarts signalés ; gcsim confirme le haut du classement.

## Phases

### Phase 1 — gcsim dans l'appli (fondation)
- Gestionnaire gcsim : téléchargement de la version officielle épinglée (consentement, taille et SHA-256 vérifiés), mise à jour proposée, lancement en processus séparé, annulation, progression.
- Configuration depuis le compte (fait : `miga-gcsim::config`), clés gcsim tirées de son catalogue et embarquées dans les données ; Voyageur, personnages absents de gcsim signalés.
- Bibliothèque de rotations : configurations publiées par la communauté (KQM Sim Database, gcsim.app), avec auteur, lien et version ; remplacement des builds par ceux du joueur ; énergie de l'ennemi reprise de la configuration publiée.
- Écran : « Simuler avec gcsim » sur une équipe ; DPS moyen et dispersion, part par personnage, réactions, actions échouées (énergie, temps de recharge) ; lien vers le visualiseur gcsim.
- **Critère de sortie** : pour 3 équipes publiées, le DPS gcsim lancé par M.I.G.A. avec les builds de la publication reproduit le chiffre publié (à la dispersion près).

### Phase 2 — Confiance
- Stats finales : comparaison automatique avec les `end_stats` de gcsim et avec la fiche en jeu du joueur (saisie ou capture) ; écarts listés.
- Moteur maison étalonné sur gcsim (équipes de la bibliothèque) ; chaque écran indique « estimation » tant que l'écart n'est pas sous un seuil documenté.
- Audit des écrans existants : retirer ou marquer ce qui n'est pas validé (ex. comparateur d'armes « un coup, conditions toutes actives »).
- **Critère** : aucun chiffre affiché sans sa nature ; stats finales identiques à gcsim pour tous les personnages du compte de test (hors effets non modélisés listés).

### Phase 3 — Extraction du compte par lecture réseau (comme Teyvat.me)
- Étude préalable : fonctionnement public d'Irminsul et de Teyvat.me, faisabilité, risques (conditions d'utilisation de HoYoverse), présentée au joueur avant toute ligne de code.
- Module séparé, désactivé par défaut, consentement explicite, lecture seule, jamais d'envoi vers le jeu ; produit un JSON GOOD complet (personnages, armes, artefacts, matériaux).
- Historique des vœux par le lien du cache local du jeu (méthode paimon.moe).
- **Critère** : le JSON extrait du compte de test égale l'export de référence (Irminsul/Inventory Kamera) sur tous les objets.

### Phase 4 — Optimiseur
- Équipes candidates : compositions de la bibliothèque (communauté), statistiques d'utilisation publiées (Abîme, Théâtre) si une source accessible existe, règles de rôle et de réaction tirées des kits pour les variantes ; seulement les personnages possédés.
- Artefacts : meilleure affectation de l'inventaire réel (un artefact porté une seule fois), armes et sets, sous-stats visées.
- Contenus : Profondeurs spiralées (deux équipes sans personnage commun), Imaginarium Theater (éléments de la saison), multi-cibles.
- Pré-tri par le moteur maison, confirmation par gcsim ; chaque conseil avec son gain chiffré.
- **Critère** : sur le compte de test, l'ordre des 5 premières équipes est le même que celui obtenu en lançant gcsim sur toutes les candidates.

### Phase 5 — Progression et farm
- Ce qu'il faut monter ensuite (niveau, aptitudes, arme), gain gcsim par résine dépensée, matériaux manquants, domaines du jour.

### Phase 6 — Vœux
- Probabilités, pity, garantie, budget ; valeur d'un personnage ou d'une constellation sur le compte du joueur (gcsim) ; plan de primo-gemmes.

### Phase 7 — Mises à jour
- Bouton « Mettre à jour » : données du jeu, version de gcsim, bibliothèque de rotations, avec la version affichée et les changements.

## Ce que devient l'existant
| Existant | Devient |
|---|---|
| Import GOOD, compte mémorisé, données FR/EN, vocabulaire officiel | Conservé (entrée et affichage) |
| Moteur couches 1–7 (stats, réactions, buffs, chronologie, jauge) | Pré-trieur « estimation », étalonné sur gcsim |
| Comparateurs d'armes et de sets, tableaux % DPS | Marqués « estimation » ; refaits sur gcsim en phase 4 |
| Rotations sourcées, invocations, règles de fenêtres | Servent au pré-trieur ; la référence devient les configurations gcsim publiées |
| `crates/miga-gcsim` | Fondation de la phase 1 |
| Interface oni, dock, assistant | Conservée |
