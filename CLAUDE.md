# Règles du projet (pour les sessions de développement)
- Répondre en français ; code, identifiants et commentaires en anglais.
- Le cahier des charges d'origine est résumé dans `docs/` ; décisions dans `docs/DECISIONS.md`, état dans `docs/PROGRESS.md` (à tenir à jour).
- Zéro invention : toute donnée de jeu porte sa source ; sinon `UNKNOWN`. Aucune fuite dans les données.
- Rien du compte de test (`fixtures/private/`, ignoré par git) ne doit entrer dans `src/` ni dans un commit.
- gcsim est AGPL : ne jamais copier son code.
- Lire les gros JSON par script, jamais en entier dans la conversation.
- Plan directeur : `docs/PLAN.md`. Tout chiffre de combat vient du JSON du compte + gcsim. La matrice de dégâts maison (couches 2–7) est abandonnée : ne plus la développer ni l'afficher comme résultat ; seules les stats finales sont gardées, vérifiées contre gcsim. Chaque chiffre affiché porte sa nature (gcsim / validé / estimation).
- Ne commiter que si `cargo test --workspace` est vert (aucune ligne `error` ni `FAILED`).
- **Certain ou rien** : chaque fonction de l'appli doit reposer sur une source exacte (données du jeu, JSON du compte, mesure gcsim affichée comme mesure). Pas d'étiquette, de seuil ni d'heuristique maison ; sans source certaine, on ne l'implémente pas.
