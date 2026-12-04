# M.I.G.A.

Application Windows, 100 % locale, qui relie ton compte Genshin Impact (export JSON GOOD / Leyline via [teyvat.me](https://teyvat.me), Inventory Kamera ou Irminsul) à [gcsim](https://github.com/genshinsim/gcsim) et aux rotations publiées sur [db.kqm.gg](https://db.kqm.gg). Tous les calculs tournent sur ton PC — aucune donnée de compte ne quitte ta machine.

**Projet de fan non officiel, non affilié à HoYoverse.** Les noms, visuels et données du jeu appartiennent à leurs propriétaires respectifs.

## Installation (Windows)

1. Télécharge `MIGA_x.x.x_x64-setup.exe` dans l'onglet **Releases** de GitHub.
2. **Note Windows SmartScreen** : comme M.I.G.A. est un projet open-source indépendant sans certificat payant, Windows peut afficher *« Windows a protégé votre ordinateur »* — clique sur **Informations complémentaires → Exécuter quand même** (ou compile-le toi-même depuis les sources).
3. Exporte ton compte au format **GOOD JSON** (recommandé : [teyvat.me](https://teyvat.me) / Leyline) et dépose le fichier dans M.I.G.A.
4. L'application télécharge le binaire officiel de `gcsim` (vérifié par SHA-256) et les rotations de `db.kqm.gg` avec ton accord, puis propose automatiquement les futures mises à jour de `gcsim` en un clic.

> **Limites connues** : M.I.G.A. s'appuie sur `gcsim` et `db.kqm.gg`. Les personnages et armes sortis très récemment peuvent ne pas encore être simulables tant qu'ils ne sont pas ajoutés à `gcsim`.

## Écrans

- **Accueil** : résumé du compte, Top 5 `gcsim` unifié (n° 1 mis en avant + n° 2 à 5), équipes enregistrées en jeu avec portraits et rangs `gcsim`, et personnages non encore pris en charge par `gcsim`.
- **Équipes actuelles** : toutes les rotations publiées que tu peux jouer avec ton équipement actuel, classées par DPS réel mesuré par `gcsim` (avec confirmation à 1 000 combats, filtre *1 équipe par carry*, solveur **Build complet** arme × sets × 5 artefacts × seuil ER, **Quel set farmer ?**, comparateur et rotations personnalisées).
- **Équipes potentielles** : simule le vrai potentiel de ton compte (personnages & armes niv. 90, talents ≥ 9/9/9, constellations et raffinements réels conservés, assemblage de sets 4p depuis ton inventaire, sauvetage ER et affinage du Top 5 par le solveur complet).
- **Mes personnages** : roster complet avec portraits, badges `C0R1` / `C0R0` (détection automatique des armes signatures), hub d'optimisation directement dans chaque fiche (*Build complet*, *Armes*, *Sets & Farm*) et stats finales `gcsim`.

## Crédits & sources
- Simulation de combat : [genshinsim/gcsim](https://github.com/genshinsim/gcsim) (binaire officiel téléchargé localement, jamais redistribué ni copié).
- Rotations communautaires : [KQM Sim Database](https://db.kqm.gg).
- Portraits & icônes : [frzyc/genshin-optimizer](https://github.com/frzyc/genshin-optimizer).

## Développement
- Tests Rust : `cargo test --workspace`
- Lint Rust : `cargo clippy --workspace --all-targets -- -D warnings`
- Tests interface : `cd app && npm test`
- Développement : `cd app && npx tauri dev`
- Build Windows (`.exe` + installateur NSIS) : `cd app && npx tauri build`

Documentation détaillée : `docs/GUIDE.md`, `docs/PLAN.md`, `docs/TODO.md`, `docs/SOURCES.md`, `docs/DECISIONS.md`, `docs/RELEASING.md`.
