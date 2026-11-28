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

## Prochaines étapes (M1)
1. `crates/miga-gamedata` : outil d'ingestion depuis Genshin Optimizer (commit épinglé, provenance, filtre des non-sortis, noms FR/EN), `THIRD_PARTY_NOTICES.md`.
2. Audit F1 : clés inconnues contre gamedata, rareté, armes de réserve, sets, personnages à constellation élevée sans build.
3. Lecture des extensions Leyline (Abîme, Théâtre, résine, équipes en jeu).
4. Éditeur manuel et export GOOD.

## Plus tard
- M2 vœux (dont historique automatique), M3 moteur, M4 équipes et « et si », M5 capture (processus élevé séparé).
