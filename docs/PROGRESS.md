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

## À vérifier
- **Armes et sets** de `released.json` : pas encore passés en revue (seule la liste des personnages l’a été).
- Manekin / Manekina : absents de Genshin Optimizer ; nature à instruire (personnages du mode Miliastra ?).
- L’import via l’interface n’a pas encore été essayé à la main par l’utilisateur.

## Prochaines étapes (M1)
1. Revue des armes et sets non sortis (sources multiples).
2. Lecture des extensions Leyline : Abîme, Théâtre, résine, équipes enregistrées en jeu.
3. Éditeur manuel et export GOOD.
4. Bouton « Mettre à jour les données » (réutilise `miga-gamedata::ingest`).

## Plus tard
- M2 vœux (dont historique automatique), M3 moteur, M4 équipes et « et si », M5 capture (processus élevé séparé).
