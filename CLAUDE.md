# Règles du projet (pour les sessions de développement)
- Répondre en français ; code, identifiants et commentaires en anglais.
- Le cahier des charges d'origine est résumé dans `docs/` ; décisions dans `docs/DECISIONS.md`, état dans `docs/PROGRESS.md` (à tenir à jour).
- Zéro invention : toute donnée de jeu porte sa source ; sinon `UNKNOWN`. Aucune fuite dans les données.
- Rien du compte de test (`fixtures/private/`, ignoré par git) ne doit entrer dans `src/` ni dans un commit.
- gcsim est AGPL : ne jamais copier son code.
- Lire les gros JSON par script, jamais en entier dans la conversation.
- Plan directeur : `docs/PLAN.md`. gcsim est la référence de tout chiffre de combat fiable ; le moteur maison est une « estimation ». Chaque chiffre affiché porte sa nature (gcsim / validé / estimation).
- Ne commiter que si `cargo test --workspace` est vert (aucune ligne `error` ni `FAILED`).
