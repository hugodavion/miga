# M.I.G.A.

Application Windows, 100 % locale, qui relie le compte Genshin Impact d'un joueur (son export JSON GOOD / Leyline) à gcsim, le simulateur de combat de la communauté. M.I.G.A. lit le compte, le fait simuler par gcsim et traduit les résultats : rien d'autre n'est affiché que l'export, les mesures de gcsim, les rotations publiées par la communauté et les données officielles du jeu.

**Projet de fan non officiel, non affilié à HoYoverse.** Les noms et données du jeu appartiennent à leurs propriétaires.

## Écrans
- **Accueil** : état du compte tel qu'exporté, meilleure équipe et top 5 selon gcsim, ce que l'export signale (étoiles manquantes, personnages sans arme ou incomplets), personnages à équiper pour débloquer des équipes, équipes enregistrées en jeu.
- **Mes équipes** : chaque rotation publiée (KQM Sim Database) que le joueur peut jouer, rejouée par gcsim avec ses builds et classée par son DPS ; mesures gcsim (réactions, dégâts par élément, auras, attentes).
- **Mes personnages** : chaque personnage tel qu'exporté et ses stats finales selon gcsim.

gcsim n'est pas fourni : l'appli télécharge la version officielle épinglée avec l'accord du joueur et vérifie son empreinte.

## Structure
- `crates/miga-account` : lecture de l'export GOOD / Leyline.
- `crates/miga-gamedata` : données officielles du jeu (noms, éléments, raretés, stats principales d'artefact) ; `crates/miga-ingest` les régénère.
- `crates/miga-audit` : ce que contient l'export et ce qu'il signale.
- `crates/miga-gcsim` : pont vers gcsim (configurations, exécution, lecture des résultats, base KQM).
- `app/` : application Tauri (Rust + React/TypeScript).

## Commandes
- Tests : `cargo test --workspace` (cœur Rust) et `cd app && npm test` (interface)
- Développement : `cd app && npx tauri dev`
- Build : `cd app && npx tauri build`

Pour les joueurs : `docs/GUIDE.md` (exporter son compte, les écrans, d'où vient chaque chiffre).

Documentation : `docs/PLAN.md` (but, règle « certain ou rien », phases), `docs/TODO.md` (choses à faire), `docs/SOURCES.md`, `docs/UPDATING.md`, `docs/DECISIONS.md`, `docs/PROGRESS.md`, `docs/RELEASING.md` (publier une version signée).
