# Mise à jour à chaque version du jeu

Objectif : intégrer chaque nouveauté (personnages jouables, armes, sets, réactions) sans
jamais livrer de fuite.

## 1. Données générées
1. Attendre que Genshin Optimizer ait publié le contenu de la nouvelle version
   (il l'ajoute après la sortie en jeu : 7.1 le 2026-10-06, 7.2 le 2026-11-10).
2. Lancer l'ingestion sur le nouveau commit :
   ```
   cargo run -p miga-ingest -- --commit <sha> --game-version <x.y>
   ```
3. Lire le rapport :
   - `heldBack` : nouvelles clés en amont. Pour chacune, **confirmer la sortie avec au
     moins deux sources** (annonce officielle, communiqué de presse, wiki, joueur), puis
     l'ajouter à `gamedata/released.json` avec sa preuve dans `evidence`.
   - `diff` : multiplicateurs ou stats modifiés. Tout personnage modifié perd sa
     validation (`docs/VALIDATION.md`) jusqu'à re-vérification.
   - `missing texts` : entrées sans texte localisé ; à signaler dans l'interface.
4. Relancer l'ingestion, puis `cargo test` (les tests vérifient qu'aucune clé hors liste
   blanche n'est livrée).

## 2. Ce qui n'est pas généré (travail manuel, avec sources)
- Kits de personnages pour le moteur (logique des passifs et constellations).
- Formules de nouvelles réactions.
- Rotations d'équipes.
- Ennemis (niveau, résistances) et bénédictions d'Abîme.

## 3. Livraison
- `cd app && npx tauri build`, note de version listant le nouveau contenu.
- Plus tard : paquet de données importable par le bouton « Mettre à jour les données »
  sans réinstaller l'application.

## Images des actions (gcsim)
1. Récupérer gcsim (clone partiel, lu comme données) au commit voulu.
2. `node tools/extract-frames.mjs <gcsim>/internal/characters <commit>` → `gamedata/frames.json`.
3. `node tools/build-actions.mjs` → `gamedata/actions.json` (lire le résumé de couverture et la liste `unmapped`).
4. `cargo test --workspace`.
5. `node tools/build-windows.mjs` → `gamedata/windows.json` (lire le nombre de règles et `unresolved`).
6. `node tools/extract-icd.mjs <gcsim> <commit>` → `gamedata/icd.json`.

## gcsim
1. Nouvelle version : mettre à jour `crates/miga-gcsim/src/run.rs` (étiquette, commit, adresse, taille, SHA-256 mesurés sur le fichier officiel).
2. `node tools/extract-gcsim-keys.mjs <catalogue du commit> <étiquette> <commit>` → `gamedata/gcsim_keys.json`.
3. Relancer `cargo run -p miga-gcsim --example reproduce` sur des configurations publiées : elles doivent redonner leur DPS.
