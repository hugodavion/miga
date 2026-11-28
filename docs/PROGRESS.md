# Avancement

_Dernière mise à jour : 2026-11-28_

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

## À vérifier
- **Armes et sets** de `released.json` : pas encore passés en revue (seule la liste des personnages l’a été).
- Manekin / Manekina : absents de Genshin Optimizer ; nature à instruire (personnages du mode Miliastra ?).
- L’import via l’interface n’a pas encore été essayé à la main par l’utilisateur.

## Prochaines étapes (vers le DPS d’équipe réel)
1. **Buffs des personnages** (passifs, constellations, buffs d’équipe des soutiens : Bennett, Furina, Kazuha…) extraits comme les armes, avec leurs niveaux d’aptitude.
2. **Équipes** : 4 personnages du compte, buffs croisés (scope équipe / autres), résonances élémentaires, contexte d’aura ennemie (qui règle aussi les conditions de sets comme Marcheur du feu).
3. **Rotations sourcées** par équipe (liste d’actions, durée) → DPS d’équipe et DPS personnel, comme les tableaux communautaires.
4. **Investissements** : graphiques par personnage pour constellations, armes et raffinements (“C1 +x %”, “R5 +y %”), et « quoi améliorer ensuite ».
5. Réactions appliquées aux coups (vaporisation, fonte, additives).
6. Simulateur de vœux (M2).

## Plus tard
- M2 vœux (dont historique automatique), M3 moteur, M4 équipes et « et si », M5 capture (processus élevé séparé).
