# Publier une version de M.I.G.A. (mises à jour signées)

Le joueur met à jour M.I.G.A. (programme et données du jeu ensemble) depuis « À propos »,
sans réinstaller. L'installateur n'est lancé que si sa signature correspond à la clé
publique intégrée au programme. Un programme construit sans clé ni adresse le dit et ne
cherche jamais de mise à jour.

## Une seule fois

1. **Créer la clé de signature** (à garder secrète, jamais dans le dépôt) :
   ```powershell
   npm --prefix app run tauri signer generate -- -w "$env:USERPROFILE\.tauri\miga.key"
   ```
   Elle produit `miga.key` (privée, avec son mot de passe) et `miga.key.pub` (publique).
   Perdre la clé privée = ne plus pouvoir publier de mise à jour acceptée par les
   versions déjà installées.
2. **Créer le dépôt GitHub** du projet et y pousser `main`. Les versions sont publiées
   dans ses Releases ; l'adresse du flux est alors
   `https://github.com/<propriétaire>/<dépôt>/releases/latest/download/latest.json`.

## À chaque version

1. Monter la version dans `app/src-tauri/tauri.conf.json` et `app/src-tauri/Cargo.toml`.
2. Vérifier : `cargo test --workspace`, `cd app && npm test`.
3. Construire avec la clé et l'adresse :
   ```powershell
   $env:MIGA_UPDATER_PUBKEY = Get-Content "$env:USERPROFILE\.tauri\miga.key.pub" -Raw
   $env:MIGA_UPDATER_ENDPOINT = "https://github.com/<propriétaire>/<dépôt>/releases/latest/download/latest.json"
   $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\miga.key" -Raw
   $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<mot de passe>"
   npm --prefix app run tauri build -- --config '{\"bundle\":{\"createUpdaterArtifacts\":true}}'
   ```
   Dans `target/release/bundle/nsis/` : `MIGA_<version>_x64-setup.exe` et son `.sig`.
4. Écrire `latest.json` :
   ```json
   {
     "version": "<version>",
     "pub_date": "<date ISO 8601, ex. 2026-12-01T12:00:00Z>",
     "platforms": {
       "windows-x86_64": {
         "signature": "<contenu du fichier .sig>",
         "url": "https://github.com/<propriétaire>/<dépôt>/releases/download/v<version>/MIGA_<version>_x64-setup.exe"
       }
     }
   }
   ```
5. Créer la Release `v<version>` sur GitHub avec l'installateur, son `.sig` et
   `latest.json`.

## gcsim et les rotations

Ils ne passent pas par ce flux :
- **Rotations (KQM Sim Database)** : bouton « Mettre à jour les rotations ».
- **gcsim** : l'appli lit la dernière version publiée sur GitHub, avec la taille et le
  SHA-256 que GitHub publie, et ne l'utilise qu'après le contrôle de compatibilité
  (`crates/miga-gcsim/src/compat.rs`). Pour livrer une nouvelle version de gcsim par
  défaut, changer `PINNED` dans `crates/miga-gcsim/src/run.rs` (tag, adresse, taille,
  SHA-256, commit), vérifier les tables de lecture (`result.rs`, ordre des stats) et
  relancer `MIGA_GCSIM=<chemin> cargo test -p miga-gcsim --test release`.
