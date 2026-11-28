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

## À vérifier
- **Armes et sets** de `released.json` : pas encore passés en revue (seule la liste des personnages l’a été).
- Manekin / Manekina : absents de Genshin Optimizer ; nature à instruire (personnages du mode Miliastra ?).
- L’import via l’interface n’a pas encore été essayé à la main par l’utilisateur.

## Prochaines étapes
1. Faire comparer par l’utilisateur 2–3 fiches de stats finales avec l’écran du jeu.
2. Couche 3 : dégâts d’un coup (multiplicateurs de talents alignés sur leurs libellés, DÉF, RÉS, CRIT, réactions), d’abord pour quelques personnages.
3. Extensions Leyline : Abîme, Théâtre, résine, équipes enregistrées.
4. M2 vœux (simulateur + historique automatique).

## Plus tard
- M2 vœux (dont historique automatique), M3 moteur, M4 équipes et « et si », M5 capture (processus élevé séparé).
