# Décisions

| Date | Décision | Raison |
|---|---|---|
| 2026-11-28 | Projet dans `~/code/miga`, dépôt git local, branche `main` | Choix de l'utilisateur |
| 2026-11-28 | Interface et noms **FR + EN** dès le départ | Choix de l'utilisateur |
| 2026-11-28 | Licence du projet : **MIT** | Choix de l'utilisateur |
| 2026-11-28 | gcsim (AGPL-3.0) : étude et oracle lancé à part seulement, aucune copie de code | Incompatible avec une licence MIT |
| 2026-11-28 | Le compte réel de test vit dans `fixtures/private/` (ignoré par git), anonymisé (uid, pseudo, signature, anniversaire, gameData retirés) | Le dépôt sera public (MIT) : aucune donnée de compte réel ne doit y entrer |
| 2026-11-28 | **Gate 0 validé** par l'utilisateur, avec les amendements ci-dessous | — |
| 2026-11-28 | **Architecture : Tauri 2 + cœur Rust** (import, données, moteur, optimiseur, capture) et interface TypeScript. Remplace Electron + moteur TS | Choix de l'utilisateur : la capture impose Rust ; vrai parallélisme pour Monte-Carlo et recherche d'équipes ; exécutable léger |
| 2026-11-28 | Données de jeu : générées en développement depuis Genshin Optimizer (MIT, attribution) et **embarquées** dans l'exécutable, **plus un bouton « Mettre à jour les données »** (téléchargement d'une source publique, rapport de différences, ancienne version gardée). Jamais de lecture des fichiers du jeu installé | Autonomie à l'exécution sans contourner le chiffrement des fichiers du jeu |
| 2026-11-28 | **Capture automatique du compte** (comme Teyvat.me) : capture locale du trafic du jeu via `pktmon`, **désactivée par défaut**, activée seulement après un écran de consentement (ce qui est lu, droits admin, risque de bannissement non nul et non chiffrable). Exception consciente à la règle §0.6 du cahier des charges, décidée par l'utilisateur. L'import JSON reste disponible | Exigence d'autonomie de l'utilisateur (annule la décision précédente de retrait) |
| 2026-11-28 | Capture : réutiliser les bibliothèques MIT `auto-artifactarium` et `pktmon` (compilées dans l'app, attribution dans `THIRD_PARTY_NOTICES.md`) ; licences à revérifier à l'intégration | Licences MIT vérifiées le 2026-11-28 ; ce sont des bibliothèques, pas des outils tiers lancés à l'exécution |
| 2026-11-28 | La capture tourne dans un **processus séparé élevé** (`miga-capture`) ; l'application principale reste sans droits admin | Limiter la surface privilégiée |
| 2026-11-28 | **Historique des vœux automatique** : lecture seule de l'URL d'historique dans le cache local du jeu, puis appel à l'API officielle de HoYoverse ; pity et garantie calculés. Saisie manuelle toujours possible | Choix de l'utilisateur |
| 2026-11-28 | Compte : import GOOD toutes sources, éditeur manuel, export GOOD | Ne pas enfermer l'utilisateur |
| 2026-11-28 | Rust installé via rustup (stable, profil minimal + clippy, rustfmt) dans le dossier utilisateur | Accord de l'utilisateur |
| 2026-11-28 | Données de jeu générées depuis Genshin Optimizer, **commit épinglé `39eccbe`** (2026-11-23), via `crates/miga-ingest` (Rust, réutilisable par le futur bouton de mise à jour) | Clés identiques au format GOOD ; licence MIT ; attribution dans `THIRD_PARTY_NOTICES.md` |
| 2026-11-28 | **Liste blanche `gamedata/released.json`** : Genshin Optimizer contient aussi du contenu non sorti. Toute nouvelle clé en amont est retenue jusqu'à confirmation avec preuve. Somnia retenue (aucune source). Personnages récents confirmés par l'utilisateur et par communiqués de presse | Règle zéro fuite ; « multiplier les sources » (consigne de l'utilisateur) |
| 2026-11-28 | Pourcentages stockés en fractions dans `gamedata` (0,12 = 12 %), conversion explicite depuis les sous-stats GOOD (en points de %) | Éviter les erreurs silencieuses d'unité |
| 2026-11-28 | Voyageur : une entrée par élément (`TravelerCryo`…), tables de talents de Lumine par défaut et d'Aether à part (seules les attaques normales diffèrent) | Le format GOOD ne donne pas le sexe du Voyageur : futur réglage de profil |
| 2026-11-28 | **Interface orientée joueur** : l'accueil dit quoi faire (actions classées), les connaissances brutes (formules, textes) restent accessibles dans « Encyclopédie » mais ne sont plus l'entrée principale. Style verre dépoli aux couleurs du jeu, aucun emoji | Consigne de l'utilisateur : simple, rapide, « calculé pour lui » |
| 2026-11-28 | Le dernier compte importé est gardé dans le dossier de données de l'application (`%APPDATA%\app.miga.desktop\account.json`), avec un bouton « Oublier ce compte » | Confort : pas de ré-import à chaque lancement ; reste local |
| 2026-11-28 | Les personnages des **équipes enregistrées en jeu** sont considérés comme actifs et passent en tête des actions | Seul signal factuel des priorités du joueur disponible sans moteur de dégâts |
| 2026-11-28 | Indicateur de qualité d'artefacts : **Valeur CRIT** (2 × Taux CRIT + DGT CRIT des sous-stats) | Métrique communautaire standard, factuelle ; ne remplace pas le calcul de dégâts |
