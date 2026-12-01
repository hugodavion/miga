# Règles du projet (pour les sessions de développement)
- Répondre en français ; code, identifiants et commentaires en anglais.
- Le cahier des charges d'origine est résumé dans `docs/` ; décisions dans `docs/DECISIONS.md`, état dans `docs/PROGRESS.md`, tâches dans `docs/TODO.md` (à tenir à jour : cocher ce qui est fait, ajouter ce qui est découvert).
- Zéro invention : toute donnée de jeu porte sa source ; sinon `UNKNOWN`. Aucune fuite dans les données.
- Rien du compte de test (`fixtures/private/`, ignoré par git) ne doit entrer dans `src/` ni dans un commit.
- gcsim est AGPL : ne jamais copier son code.
- Lire les gros JSON par script, jamais en entier dans la conversation.
- Plan directeur : `docs/PLAN.md`. M.I.G.A. relie l'export JSON du joueur à gcsim et traduit les résultats : tout chiffre de combat ou de stats vient de gcsim (affiché comme mesure, avec le nombre de combats et la version). Aucun moteur, formule, score ou estimation maison.
- Ne commiter que si `cargo test --workspace` et `cd app && npm test` sont verts (aucune ligne `error` ni `FAILED`).
- **Certain ou rien** : chaque fonction de l'appli doit reposer sur une source exacte (données du jeu, JSON du compte, mesure gcsim affichée comme mesure). Pas d'étiquette, de seuil ni d'heuristique maison ; sans source certaine, on ne l'implémente pas.
