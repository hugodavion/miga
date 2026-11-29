# Feuille de route

_Mise à jour : 2026-11-29. L'état détaillé est dans `PROGRESS.md`, les choix dans `DECISIONS.md`._

## Déjà livré
Import GOOD/Leyline et compte mémorisé · données de jeu FR/EN (personnages, armes, sets, textes) · audit et actions « À faire » · stats finales · dégâts par coup · buffs d'armes, de sets et de personnages · équipes (buffs croisés, résonances, RÉS ennemie, réactions) · comparateurs d'armes et de sets (seul ou en équipe) · encyclopédie · interface plein écran avec dock.

## Prévu, dans l'ordre

### 1. Rotations et DPS réel
- ✅ Moteur de rotation, DPS d'équipe et personnel, tableau % DPS d'équipe / % DPS personnel, saisie de rotation par le joueur.
- ✅ Bibliothèque de rotations sourcées démarrée (1 équipe : Skirk / Furina / Escoffier / Vodyanitsa, KQM, DPS partiel).
- ✅ Coups hors terrain comptés depuis des mécaniques sourcées (`gamedata/manual/mechanics.json`) ; Dépérissement de Skirk appliqué à ses 10 coups.
- ✅ Invocations sourcées utilisables dans toute rotation (12 invocations, 10 personnages).
- À faire : 1er coup du cor de Vodyanitsa (non publié) ; autres invocations périodiques (Zhongli, Collei, Kazuha, Venti, Lisa, Rosaria, Ganyu, Sara, Yaoyao, Layla, Sucrose, Diona, Ayato, Durin, Odette…), puis invocations déclenchées par l'actif (Raiden, Nahida, Yelan, Xingqiu…), ajouter d'autres rotations publiées avec durée ; vidéos précises par équipe.
- À faire : **suggestion automatique des meilleures équipes** du compte : possible honnêtement seulement pour les équipes qui ont une rotation sourcée (sinon, classement par dégâts par coup, signalé comme tel).
- Format de rotation par équipe : suite d'actions, nombre de coups, durée, source (guide, date).
- Premières rotations sourcées pour les équipes du compte de test, puis bibliothèque partagée.
- DPS d'équipe et DPS personnel ; tableau « % Team DPS / % Personal DPS » (format du cahier des charges, avec la colonne des hypothèses).
- Réactions par action de la rotation (au lieu de « chaque coup réagit »).
- Buffs à cible unique (ex. Histoire des chasseurs de dragon) donnés au seul personnage suivant.

- ✅ Moteur de chronologie image par image dans l'appli (notation communautaire, buffs à durée, jauge élémentaire).

### 2. Investissements et conseils chiffrés
- Graphiques par personnage : constellations (C1…C6), raffinements (R1…R5), armes et sets, en % de DPS.
- « Que faire ensuite » chiffré : meilleure arme possédée, set à farmer, sous-stats à viser, gain attendu.
- Optimiseur d'artefacts sur l'inventaire (meilleure combinaison pour une mesure donnée).

### 3. Farm
- Matériaux d'aptitude, d'ascension et d'armes manquants (inventaire de l'export) ; domaines du jour.
- Gain de DPS par résine dépensée (cahier des charges F5).

### 4. Vœux (M2)
- Simulateur : pity, 50/50, garantie, budget, probabilité d'obtenir une liste de cibles ; tests de régression du cahier des charges.
- Historique automatique (URL du cache local du jeu, API officielle), pity et garantie sans saisie.
- Scénarios « et si » de pull : gain d'équipe d'un nouveau personnage ou d'une constellation.

### 5. Couverture et exactitude
- Réduire les effets non modélisés (≈ 480 côté personnages, ≈ 190 côté armes) ; réactions Lunaires et Stellar dès qu'une source primaire existe.
- Validation contre des dégâts réels relevés en jeu (mannequin) et contre des références communautaires.

### 6. Autonomie
- Bouton « Mettre à jour les données » (réutilise l'ingestion) et paquet de données importable.
- Éditeur de compte manuel et export GOOD.
- Capture automatique du compte (processus séparé, désactivée par défaut, consentement explicite).

### 7. Interface et assistance
- Style cartoon-agressif rouge/noir/or, animations, suggestions contextuelles sur chaque page (en cours).
- Assistant de démarrage après import : « ton équipe la plus forte », « ce qui bloque à l'Abîme », « ton prochain pull ».
