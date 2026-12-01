# Avancement

_Dernière mise à jour : 2026-11-30_

## Fait
- Gate 0 validé (avec amendements : Tauri + cœur Rust, capture automatique réintégrée). Voir `DECISIONS.md`.
- Rust 1.100.1 installé (rustup, profil minimal + clippy, rustfmt).
- Workspace cargo : `crates/miga-account` + `app/src-tauri`.
- `miga-account` : modèle GOOD brut, modèle normalisé, import avec réparations signalées (alias `Traveler`, doublons, bornes, slots et stats inconnus, emplacements inconnus, plusieurs armes équipées). UID, pseudo, signature jamais lus.
- Tests : 5 passent (compte vide, débutant, cas limites, refus des fichiers non GOOD, compte réel privé sans avertissement). Clippy : 0 avertissement.
- Application Tauri : import d'un fichier, résumé, avertissements, tableau du box (constellation, arme, sets). Interface FR/EN. Icône maison.
- Build : `target/release/miga-app.exe` et installateur `target/release/bundle/nsis/MIGA_0.1.0_x64-setup.exe` (~2 Mo). L'exécutable démarre ; l'import via l'interface n'a pas encore été essayé à la main.

## Commandes
- Tests : `cargo test`
- Dev : `cd app && npx tauri dev`
- Build : `cd app && npx tauri build`

## Observations sur l'export (à exploiter)
- `gi_wardrobe.teams` : équipes enregistrées en jeu.
- `gi_endgame.theater` : Théâtre imaginaire.
- `gi_tasks.resin` : `value` + `nextAt`.
- Sous-stats avec `initialValue`, `unactivatedSubstats`, `totalRolls`.

## Fait (suite, 2026-11-28)
- `crates/miga-gamedata` : schéma propre, données embarquées (129 personnages, 254 armes, 63 sets, noms FR/EN, courbes, ascension, tables de talents brutes), transformation d’ingestion + rapport de différences. 6 tests.
- `crates/miga-ingest` : outil de génération depuis un commit épinglé de Genshin Optimizer.
- `gamedata/released.json` : liste blanche avec preuves ; Somnia retenue.
- `crates/miga-audit` : audit F1 factuel (noms localisés, élément, rareté, arme, sets, bonus actifs, drapeaux, armes en réserve, contenu inconnu, type d’arme incompatible). 3 tests. Sur le compte réel : seuls Manekin et Manekina sont inconnus.
- Interface : audit affiché, noms FR/EN, source des données en pied de page.

## Fait (suite 2, 2026-11-28) — base de connaissances
- Textes FR/EN embarqués (`gamedata/texts/`) : description, titre, aptitudes (attaque, compétence, déchaînement), passifs, 6 constellations, libellés des lignes de multiplicateurs ; passif de chaque arme R1→R5 ; effets de set et noms des pièces. Seule l’arme Quantum Cat-alyst n’a pas de texte en amont.
- Calcul des stats de base personnage/arme par niveau et ascension, validé sur des valeurs affichées en jeu (Bennett niv. 90, Lame de la Voûte d’Azur niv. 90).
- Revue des armes/sets : Genshin Optimizer n’ajoute le contenu qu’après la sortie (historique des commits) → acceptés. Somnia toujours retenue (aucun texte, aucune source).
- Interface au thème inspiré du jeu : barre latérale, pages Mon compte, Personnages (grille, filtres, fiche complète), Armes (filtres, stats, passif par raffinement), Artefacts (effets). Réactions, Vœux, Simulateur annoncés « Bientôt ».
- Procédure de mise à jour à chaque patch : `docs/UPDATING.md`.
- 19 tests verts.

## Fait (suite 3, 2026-11-28) — moteur couches 1 et 2
- `crates/miga-engine` : stats finales hors combat (base, arme, passif d’arme permanent selon raffinement, artefacts, bonus de set 2 pièces) avec détail de chaque contribution ; affichées dans « Mon compte » (clic sur un personnage).
- `gamedata/manual/set_bonuses.json` : 65 bonus 2 pièces, vérifiés automatiquement contre le texte du jeu.
- Réactions : amplifiantes, additives, transformatives, Cristallisation, avec tables de niveau (0–200) ; Lunaires et Stellar listées sans chiffre (non vérifiées). Page « Réactions » avec calculateur (niveau, maîtrise, bonus, RÉS).
- 30 tests verts.

## Fait (suite 4, 2026-11-28) — refonte de l’interface
- Accueil : résine (estimation en direct), Abîme, Théâtre, Bénédiction lunaire, expéditions, monnaie du royaume ; liste « À faire » classée (étoiles manquantes, personnages actifs à équiper, artefacts à monter, pièce manquante pour un bonus, armes 5★ inutilisées) ; équipes enregistrées en jeu avec Valeur CRIT.
- Personnages : cartes en verre (mes personnages / tous, filtres), panneau latéral Build (arme, Valeur CRIT, artefacts au max, bonus actifs, stats finales) et Fiche (textes, stats de base, aptitudes, constellations).
- Encyclopédie : armes, sets, réactions regroupés.
- Glisser-déposer du fichier, compte mémorisé localement, FR/EN mémorisé.
- Lecture des extensions Leyline (`miga-account::extras`), alias `Traveler` résolu dans les équipes et expéditions.
- 36 tests verts. Vérifié à l’écran sur le compte réel.

## Fait (suite 5, 2026-11-28) — moteur couche 3
- `tools/extract-kits.mjs` : extraction statique des kits (coups, ligne de multiplicateur, stat de scaling, type d’attaque, élément, bonus C3/C5) → `gamedata/kits.json` : 1 893 coups, 192 non couverts (formules spéciales, listés).
- `miga-engine::damage` : dégâts moyens / CRIT / sans CRIT de chaque coup avec les stats finales et les niveaux d’aptitude (+3 de constellation), contre un ennemi configurable.
- Interface : section « Dégâts par coup » dans le panneau de chaque personnage, hypothèses affichées.
- 41 tests verts.

## Fait (suite 6, 2026-11-28) — couche 4 : buffs et comparateurs
- `tools/extract-buffs.mjs` → `gamedata/buffs.json` : 317 effets d’armes (121 armes entièrement modélisées), 113 effets de sets ; le reste listé.
- `miga-engine::combat` : stats de combat (passifs d’arme, sets 2 et 4 pièces) sous hypothèses explicites ; comparateurs d’armes et de sets en % d’une référence.
- Page « Simulateur » : choix du personnage et de la mesure, graphique en barres façon communauté (référence 100 %, armes possédées, notes « non modélisé » / « suppose ses conditions »), interrupteurs d’hypothèses. Bouton « Comparer armes et sets » depuis la fiche personnage.
- Contrôle de plausibilité : Voyageur Cryo, Plume hivernale du lac blanc à 96,4 % de la Lame exaphane R3 (Icy Veins : 97–98 % de l’Exaphane R5).
- 47 tests verts.

## Fait (suite 7, 2026-11-29) — couche 5 : équipes
- `tools/extract-char-buffs.mjs` → `gamedata/char_buffs.json` : 542 buffs de personnages ; `tools/lib/dm.mjs` partagé avec l’extracteur de kits.
- `miga-engine::team` : buffs croisés, effets d’équipement partagés, résonances, réductions de RÉS/DÉF, réactions (vaporisation, fonte, intensification, propagation), dégâts plats ajoutés.
- Page « Équipes » : équipes enregistrées en jeu ou composées, stats de chaque membre et écart vs seul, buffs reçus avec leur source, résonances, RÉS ennemie avec sa source, coups principaux, réaction par membre ; bouton « Comparer ses armes dans cette équipe ».
- Simulateur : contexte « seul » ou « dans l’équipe X ».
- Valeurs vérifiées : Bennett 56 % de l’ATQ de base (niv. 1), Kazuha 0,04 %/maîtrise, Ancien rituel royal 4p, résonance Pyro, Furina Fanfare au maximum, Escoffier −55 % RÉS avec 4 Hydro/Cryo, Mona A4 = 20 % de la recharge.
- 46 tests verts (moteur) ; vérifié à l’écran.

## Fait (suite 8, 2026-11-29) — mécaniques sourcées
- `gamedata/manual/mechanics.json` : parfaits glacés et lame fluide d'Escoffier, membres du salon de Furina (intervalles + × 1,4), Dépérissement de Skirk (10 coups, 0,1 s). Chaque valeur porte sa source (gcsim commit 41bfe49 ou texte du jeu).
- Rotation Skirk / Furina / Escoffier / Vodyanitsa complétée : seul le cor du printemps de Vodyanitsa reste non compté.
- Moteur : `limited_hits` par membre, étapes `limited` et `factor` ; conditions à états exclusifs corrigées dans l'extracteur.
- 4 nouveaux tests (recomptage des coups, 10 déclenchements exactement, citations du jeu, un seul état de failles du néant).

## Fait (suite 9, 2026-11-29) — invocations sourcées
- `mechanics.json` restructuré (invocations + règles) ; 12 invocations de 10 personnages, comptes vérifiés à la main (Gooba 4, tornade de feu 9/12 en C4, Oz 10/12 en C6, méduse 7, anneau 8/10 en C2, boîte minestyque 11, sanctuaire du givrebois 8, Birgitta 10, Tamoto 5, parfaits 21).
- Moteur : `summon_count`, étapes `from` / `casts`, `stepCounts` dans le résultat ; commande `team_summons`.
- Écran : sélecteur « Ajouter des coups hors terrain… », utilisations par rotation et nombre de coups calculé (non vérifié à l'écran).

## Fait (suite 10, 2026-11-29) — moteur de chronologie et compilateur
- `state.rs` + `timeline.rs` : matrice de dégâts coup par coup, fenêtres de conditions, buffs limités.
- `tools/extract-frames.mjs` → `gamedata/frames.json` (114 personnages, sources de mesure citées) ; `tools/build-actions.mjs` → `gamedata/actions.json`.
- `compile.rs` : notation → chronologie pour toute équipe (changements de personnage, états, invocations).
- 63 tests verts. Pas encore dans l'interface.

## Fait (suite 11, 2026-11-29) — fenêtres de buffs
- `tools/build-windows.mjs` → `gamedata/windows.json` (+ `manual/windows.json`) ; le compilateur produit fenêtres et buffs limités depuis les lancements et les coups.
- Couverture : 7 conditions sur 498 ; le reste reste sur l'hypothèse globale (listé).

## Fait (suite 12, 2026-11-29) — lot 1 de règles
- Règles citées : Bennett (champ, actif seulement), Raiden (œil, C2, C4 décalée), Shenhe (A1, A4 appui simple/long), Sucrose (A4), Faruzan (bienfait), Xiangling (C6), Furina (Fanfare). 18 règles au total.
- Actions E/Q ajoutées : Bennett, Xiangling, Shenhe, Raiden (E), Sucrose (E), Faruzan (E).
- Ajouté : règle de progression générique (cumuls qui montent pendant la fenêtre) ; Yelan A4 (1 cumul par seconde, 14 max, actif seulement), Q de Yelan.
- Reste à faire dans ce lot : Kazuha (dépend de la réaction Dispersion), Mona (Présage), Xilonen, Citlali, Chevreuse, plumes de givre de Shenhe, déchaînement de Raiden (coups absents du kit), effets « instantané » (snapshot) des invocations.

## Fait (suite 13, 2026-11-29) — lot 2 de règles
- Nouveaux types de règles, génériques : fin d'état au changement de personnage (`endsOnSwap`), fenêtre qui démarre à la fin d'une autre (`startsAtEndOf`), déclencheurs ruée et attaque chargée.
- Règles citées : Hu Tao (Paramita Papilio, A1 en chaîne), Ganyu A4 (actif seulement), Ayaka A1 et A4 (ruée), Navia A1. 25 règles au total.
- Actions : Hu Tao E (état Paramita Papilio avec son attaque chargée), Q.
- Non traités dans ce lot (systèmes non modélisés) : Explosion nocturne (Mavuika), cumuls par réactions (Neuvillette, Clorinde), miroirs d'Alhaitham, PV sous un seuil (Hu Tao A4), flèches de Ganyu (A1).

## Fait (suite 14, 2026-11-29) — jauge branchée
- Application par coup dans `actions.json` (85 chaînes d'attaques normales, 24 déchaînements, 23 compétences automatiquement ; références manuelles pour le reste et pour les 12 invocations) ; infusion d'état (Paramita Papilio : Pyro, citation du jeu).
- Matrice en mode jauge : ICD par personnage et étiquette, réaction réelle, réactions transformatives avec leur ICD de dégâts. 79 tests verts (Vaporisation, Surcharge, Électrocution, Gel signalé).

## Fait (suite 15, 2026-11-29) — chronologie dans l'appli
- Commande `timeline_eval` (notation → matrice, jauge en option) ; noms acceptés : clé, nom complet sans espaces, ou un mot du nom officiel FR/EN qui désigne un seul membre (« Kazuha », « Raiden »).
- Page Équipes : panneau « Chronologie image par image » (saisie de la notation, durée, jauge), DPS d'équipe, parts, réactions (noms officiels), hypothèses et limites, matrice par coup, placement des actions.
- 80 tests verts ; build de l'interface OK. **Pas encore vérifié à l'écran.**

## Refonte du plan (2026-11-29)
- Nouveau plan directeur `docs/PLAN.md` (gcsim comme référence, 7 phases avec critères de sortie). Phase en cours : **1 — gcsim dans l'appli**. Décision : matrice de dégâts maison abandonnée (gcsim mesuré à 0,17 s pour 50 combats de 90 s, 0,75 s pour 1 000).
- Pont gcsim fait (`crates/miga-gcsim`) ; essai réel : la chaîne compte → configuration → gcsim → résultat fonctionne ; un script brut sans conditions bloque sur l'énergie, d'où la bibliothèque de rotations publiées.

## Phase 1 — gcsim (2026-11-29, en cours)
- **Critère de sortie atteint** : 5 configurations publiées de la KQM Sim Database (équipes Skirk), relancées telles quelles par M.I.G.A. avec gcsim v2.50.0 épinglé, donnent le DPS publié à 0,06 % près (dans 3 écarts-types).
- Base de configurations : API publique `https://db.kqm.gg/api/db?q=…` (celle du site de gcsim) ; filtre par personnage, pagination ; chaque entrée : configuration complète, auteur, description, résultat publié.
- Builds du compte à la place des builds publiés (`with_account_builds`), rotation, énergie et ennemi inchangés ; essais réels sur 5 équipes Skirk du compte de test.
- Clés gcsim embarquées (`gamedata/gcsim_keys.json`, catalogue de la version v2.50.0) ; exécution gcsim (`run.rs`, version, taille et SHA-256 épinglés).
- Dans l'appli : page « Simulations » (dock) : téléchargement de gcsim officiel sur accord (taille et SHA-256 vérifiés, fichier refusé sinon), récupération des ~6 000 configurations publiées sur accord (cache local, seules les entrées validées par la base), compositions jouables avec tes personnages (4, 3 ou 2 sur 4), simulation avec tes builds (DPS moyen ± écart-type, part par personnage, builds publiés gardés signalés). **Pas encore vérifié à l'écran.**

## Page « Mes équipes » refaite (2026-11-29)
- Retour de l'utilisateur : ordre « aléatoire » (trié par DPS publié, qui va de 44 000 à 2 millions selon les constellations supposées), page peu lisible, choix impossible.
- Désormais : analyse du compte (bouton, progression, résultat gardé tant que le compte et les rotations ne changent pas) : chaque composition publiée entièrement possédée et équipée est rejouée par gcsim avec les builds du joueur (30 combats par variante, combat de durée fixe = durée publiée, 3 processus), classement par **DPS du joueur**, filtre « avec tel personnage », top 10/25/50/tout, carte dépliable (part par personnage, attentes d'énergie/temps de recharge, écart avec les builds idéaux publiés, calcul précis à 1 000 combats), « équipes à débloquer » par personnage non équipé.
- Mesures sur le compte de test : 173 variantes en 96 s, 0 refus, 111 équipes classées ; Fischl non équipée bloque 270 équipes publiées, Nahida 186.
- Corrections : combat publié « tuer une cible de 999 999 999 PV » (durée illimitée avec des builds plus faibles) → durée fixe ; arrêt de sécurité d'une simulation après 60 s ; personnages sans arme exclus et signalés.

## Grand ménage (2026-11-30)
- Retiré : matrice de dégâts maison (moteur couches 2–7 : dégâts par coup, buffs, équipes, rotations, chronologie, jauge, compilateur de notation), ses données (kits, buffs, rotations, images, fenêtres, ICD, mécaniques), ses outils d'extraction, ses écrans (Simulateur, Équipes, rotation, chronologie, dégâts par coup) et ses commandes.
- Gardé : import du compte, données du jeu et vocabulaire, stats finales, formules de réactions (encyclopédie), audit, encyclopédie, pont gcsim et page « Mes équipes » (liens depuis l'accueil et les fiches : « Meilleures équipes avec … »).
- Prochaine étape : maquettes de l'interface (accueil, « Mes équipes ») soumises à l'utilisateur avant d'être codées.

## Thème Itto et « Mes équipes » version A (2026-11-30)
- Maquettes validées par l'utilisateur (canevas Design) : thème Itto, version A « liste + détail ».
- Thème : couleurs relevées sur le chibi fourni par l'utilisateur (principales encre #2a1420, bronze #856039, corne #bb4334 ; secondaires or #e9be62, cendre #ab9b97) ; polices Dela Gothic One et Zen Kaku Gothic New (OFL, embarquées). Le chibi sert d'icône et de logo, l'arme seulement de curseur (images fournies par l'utilisateur, à garder hors d'un dépôt public).
- Mesures gcsim gardées pour chaque équipe (`miga-gcsim::profile`) : réactions par combat, part des dégâts amplifiés (Évaporation, Fonte), dégâts par élément, temps sous chaque aura. Affichées telles quelles, sans étiquette : un « but d'équipe » déduit avec des seuils a été essayé puis retiré (pas de source certaine : ni gcsim ni la base KQM ne classent les équipes). Noms officiels via terms.json (ajout de Gel/Frozen et Brise-glace, sourcés).
- Vesna : absente du catalogue de gcsim v2.50.0 (dernière version) et de la base KQM, donc aucune équipe Vesna simulable pour l'instant.
- Page « Mes équipes » refaite : liste lisible (noms entiers, réactions mesurées, DPS), filtre par personnage, détail (mesures gcsim, dégâts par personnage, ce qui freine, écart aux builds de l'auteur). Les analyses enregistrées avant sont marquées périmées (format 2).

## Recentrage « JSON + gcsim » (2026-11-30)
- Objectif : M.I.G.A. relie l'export du joueur à gcsim et traduit ; règle « certain ou rien » (`PLAN.md`).
- Trois écrans : Accueil, Mes équipes, Mes personnages. Barre de navigation toujours visible.
- Retiré : encyclopédie (réactions, armes, sets), onglet Vœux, liste de tous les personnages du jeu, « crit value », conseils sans mesure (monter des artefacts, compléter un set, armes 5★ inutilisées), estimation de résine (valeurs de l'export seulement), stats de base au niveau 90.
- Stats finales : venues de gcsim (`gcsim_character_stats`, combat d'un seul personnage, `character_details[].snapshot`). Crate `miga-engine` supprimée ; le pont gcsim lit lui-même la table officielle des stats principales d'artefact.
- Fiche personnage : export tel quel (niveau, élévation, aptitudes, arme, artefacts par emplacement avec sous-stats) + stats gcsim + textes officiels.
- Accueil : état du compte (export), meilleure équipe et top 5 gcsim, à faire, personnages à équiper (déblocages), équipes enregistrées en jeu avec leur DPS gcsim si une rotation publiée de cette composition est classée.
- Données du jeu réduites à ce qui sert (noms, éléments, raretés, stats principales d'artefact) : 538 Ko → 60 Ko, schéma v2 ; extraction mise à jour.
- Nettoyage : 211 textes d'interface, ~130 lignes de styles, exemples et documents de la matrice (ENGINE_DESIGN, ENGINE_FEASIBILITY, TIMELINE_DESIGN, VALIDATION) supprimés ; SOURCES, PLAN, ROADMAP, UPDATING réécrits.

## Réduction au strict nécessaire (2026-11-30)
- Retiré : textes du jeu (2,5 Mo, onglet « Textes » de la fiche), personnalisation du logo et du curseur, module d'ouverture de liens (YouTube), script de mesure de l'ancien optimiseur, armes non équipées et sets de l'audit, champs de données inutilisés (région, raretés de sets), détails inutiles de la simulation précise, termes « types d'attaque », ancien README et icône source.
- Reste : lecture de l'export, audit des faits de l'export, pont gcsim, données du jeu minimales (96 Ko), 3 écrans. Analyse du compte de test inchangée après nettoyage.
- Images : chargées depuis l'appli (pas d'URL data:), compatibles avec la politique de sécurité.

## Corrections (2026-11-30)
- gcsim : un dossier de travail par personnage et par rotation (deux calculs ne partagent plus de fichier) ; réponse d'une fiche fermée ignorée ; simulation précise renvoyée avec les clés du compte (noms et couleurs justes pour Ayaka, Kazuha…) et ses propres attentes.
- Analyse : l'empreinte ne dépend plus que des personnages, armes et artefacts (un nouvel export avec les mêmes builds ne la rend plus périmée).
- Textes : retrait d'un conseil non mesuré (« plus de recharge aiderait »), d'une cause supposée des refus, d'une durée estimée et de chiffres de la base KQM qui vieillissent.
- Interface vérifiée sur un aperçu avec les données du compte de test : logo sur fond gris, libellés du dock superposés, séparateur de milliers invisible dans la police des titres, compteur « Nombre », position de défilement gardée d'une page à l'autre, titres en double : corrigés.
- Code : construction de la vue d'import séparée et testée ; format des nombres commun (`ui.tsx`).

## Deuxième passe (2026-11-30)
- Règle « certain ou rien » : un set, une arme ou une stat que gcsim ne connaît pas bloque désormais la simulation (avant, le bonus du set était ignoré sans le dire) ; format d'analyse 3.
- Performances : empreinte SHA-256 de gcsim (37 Mo) vérifiée une fois puis seulement si le fichier change ; base des rotations KQM (33 Mo) lue une fois et gardée en mémoire (avant : à chaque page et chaque simulation).
- Erreurs : codes structurés (gcsim absent, rotations absentes, build non simulable avec la raison, refus ou dépassement de temps de gcsim), traduits dans l'interface au lieu de messages techniques.
- Confort : un clic sur une équipe de l'accueil ouvre directement cette équipe ; Échap ferme la fiche ; une nouvelle analyse efface les simulations précises de l'ancienne.
- Docs et règles du projet alignées (CLAUDE.md, SOURCES, UPDATING, PLAN, ROADMAP).

## Liste de tâches, premier lot (2026-11-30)
- Fait : 1.5 corrections d'import affichées, 2.1 ce que gcsim ne connaît pas, 2.2 annulation de l'analyse, 2.3 réutilisation des mesures inchangées (61 s → 0 s sans changement, classement identique), 2.6 configuration gcsim visible et copiable, 2.8 boîte « À propos ».
- 1.1 en cours : installateur construit (3,2 Mo), démarrage vérifié ; parcours complet à faire à la main.
- Détail dans `docs/TODO.md`.

## Liste de tâches, deuxième lot (2026-12-01)
- 2.4 : les 10 meilleures compositions sont confirmées à 1 000 combats après le classement (format d'analyse 4).
- 2.7 : journal d'erreurs local miga.log et bouton pour ouvrir le dossier de l'appli.

## Meilleure arme possédée (2026-12-01)
- `miga-gcsim::optimize` : essai de chaque arme possédée sur chaque membre d'une équipe, rotation publiée de l'équipe, tri à 30 combats, confirmation à 1 000 ; mesures réutilisées (`measured-weapons.json`). Commande `gcsim_weapons`, progression et annulation.
- Écran : section « Meilleure arme possédée » du détail d'une équipe, liste complète des armes essayées, intervalle à 95 %, porteur actuel de l'arme proposée.
- Vérifié sur le compte de test (3 équipes) : Condamneur pour Mavuika +3 010 / +3 124 DPS selon l'équipe ; ailleurs, armes actuelles déjà les meilleures ou écart non mesurable.

## Artefacts : changements mesurés (2026-12-01)
- `miga-gcsim::optimize::artifacts` : essai pièce par pièce (5★ possédés), puis acceptation un par un en cumulé à 1 000 combats (seuil 3 écarts-types), total mesuré. Commande `gcsim_artifacts` (plomberie commune avec les armes : `advice`), section « Artefacts : changements mesurés ».
- Compte de test : meilleure équipe +6 124 DPS avec 4 pièces ; équipe Mavuika +1 953 avec 3 pièces.

## Multi-cibles (2026-12-01)
- Rotations à plusieurs cibles analysées, classées par nombre de cibles, DPS par cible affiché (total gcsim ÷ cibles) ; format d'analyse 5.

## Abîme, comparaison, progression (2026-12-01)
- Paires pour l'Abîme (accueil), comparaison de deux équipes et progression mesurée (détail d'une équipe) ; rotations sans durée publiée signalées.

## Qualité du code (2026-12-01)
- Pont gcsim découpé en modules, styles rangés par écran, 15 tests d'interface (Vitest), tests d'import sur d'autres formats d'export.

## Mises à jour en un clic (2026-12-01)
- « À propos » → Mises à jour : M.I.G.A. (updater signé, à activer selon `docs/RELEASING.md`), gcsim (nouvelle version vérifiée puis contrôlée sur un combat de référence), rotations.

## Sets complets (2026-12-01)
- Chaque set 4 pièces et les meilleures paires 2 + 2 que chaque membre peut assembler sont mesurés portés par gcsim ; les meilleurs de chaque forme confirmés à 1 000 combats.

## Confort (2026-12-01)
- Premier lancement guidé sur l'accueil, navigation au clavier, termes officiels anglais et « Profondeurs spiralées », mise en page vérifiée à 1000 × 640, indicateurs de chargement.

## À vérifier
- **Armes et sets** de `released.json` : pas encore passés en revue (seule la liste des personnages l’a été).
- Manekin / Manekina : absents de Genshin Optimizer ; nature à instruire (personnages du mode Miliastra ?).
- L’import via l’interface n’a pas encore été essayé à la main par l’utilisateur.

## Prochaines étapes
1. **Rotations sourcées** par équipe (actions + durée) → DPS d’équipe et DPS personnel ; tableau « % Team DPS / % Personal DPS » comme l’exemple du cahier des charges.
2. Buffs « une seule cible » (ex. Histoire des chasseurs de dragon) : ne donner qu’au personnage suivant.
3. Graphiques d’investissement par personnage (constellations, raffinements).
4. Couverture : effets encore non modélisés (≈ 480 côté personnages), affichés par équipe.
5. Simulateur de vœux (M2).

## Plus tard
- M2 vœux (dont historique automatique), M3 moteur, M4 équipes et « et si », M5 capture (processus élevé séparé).
