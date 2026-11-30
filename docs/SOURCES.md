# Sources de tout ce que M.I.G.A. affiche

Règle « certain ou rien » (voir `PLAN.md`) : chaque donnée vient de l'export du joueur, de gcsim, des configurations publiées par la communauté ou des données officielles du jeu. Ce qui n'a pas de source certaine n'est pas affiché.

## Compte du joueur
| Donnée | Source |
|---|---|
| Personnages (niveau, élévation, constellation, aptitudes), armes, artefacts (set, emplacement, niveau, rareté, stat principale, sous-stats) | Export GOOD / Leyline, lu tel quel (`crates/miga-account`) |
| Abîme, Théâtre, résine, Lune bénie, expéditions, monnaie du royaume, transformateur, équipes enregistrées | Export Leyline (valeurs au moment de l'export) |

## Chiffres de combat
| Donnée | Source |
|---|---|
| DPS, dispersion, part de chaque personnage, attentes (énergie, temps de recharge) | gcsim officiel, version épinglée (`crates/miga-gcsim/src/run.rs`), résultat lu tel quel |
| Réactions par combat, part des dégâts amplifiés, dégâts par élément, temps sous chaque aura | gcsim (`statistics.source_reactions`, `source_dps`, `element_dps`, `target_aura_uptime`) |
| Stats finales d'un personnage | gcsim (`character_details[].snapshot`, ordre des stats de gcsim v2.50.0) |
| Rotations d'équipe | KQM Sim Database (db.kqm.gg), configuration publiée avec son auteur |

## Données du jeu
| Donnée | Source | Fichier |
|---|---|---|
| Noms, éléments, raretés, types d'arme ; valeur des stats principales d'artefact par rareté et niveau (l'export ne donne que la stat, gcsim a besoin de la valeur) | Genshin Optimizer (MIT), commit épinglé, issu des données du jeu | `gamedata/gamedata.json` |
| Textes FR/EN (description, aptitudes, constellations) | Textes du jeu via Genshin Optimizer `dm-localization` | `gamedata/texts/` |
| Contenu sorti (liste blanche) | Communiqués, historique de publication de GO | `gamedata/released.json` |
| Clés gcsim des personnages, armes et sets | Catalogue de la version épinglée de gcsim | `gamedata/gcsim_keys.json` |

## Vocabulaire
| Terme | Source |
|---|---|
| Noms officiels FR/EN des réactions, stats, types d'attaque, contenus | Textes du jeu (`gamedata/manual/terms.json`, chaque entrée cite sa source) |
| Termes sans source française vérifiée (Imaginarium Theater, Blessing of the Welkin Moon) | Laissés en anglais plutôt qu'inventés |
| Réaction absente du vocabulaire | Nom donné par gcsim |
