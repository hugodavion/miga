# Sources de tout ce que M.I.G.A. affiche

> **Archivé (2026-11-30)** : les sections sur la matrice de dégâts maison (coups, buffs, rotations sourcées, invocations, images des actions, jauge, fenêtres de buffs) décrivent des données retirées du projet avec cette matrice. Les chiffres de combat viennent désormais de gcsim : voir « Simulations (gcsim) ».

Règle : **rien n'est affiché sans source.** Chaque donnée vient du jeu (via des données publiques versionnées), d'une source citée, ou de l'utilisateur. Ce qui est un **réglage** (hypothèse choisie par le joueur) est affiché comme tel à côté du résultat. Ce qui n'a pas de source n'est **pas affiché** : le logiciel dit « non modélisé » ou « non vérifié ».

## Données de jeu (générées, jamais saisies à la main)
| Donnée | Source | Fichier |
|---|---|---|
| Personnages, armes, sets, courbes, multiplicateurs | Genshin Optimizer (MIT), commit épinglé, issu des données du jeu | `gamedata/gamedata.json` |
| Textes FR/EN (aptitudes, passifs, constellations, effets) | Textes du jeu via Genshin Optimizer `dm-localization` | `gamedata/texts/` |
| Coups de chaque personnage (ligne, stat, élément) | Fichiers de formules Genshin Optimizer, lus sans exécution | `gamedata/kits.json` |
| Effets d'armes, de sets, de personnages | Idem | `gamedata/buffs.json`, `gamedata/char_buffs.json` |
| Tables de niveau des réactions, formules | Genshin Optimizer (MIT) + valeurs publiées | `gamedata/manual/reaction_level_multipliers.json`, `crates/miga-engine/src/reactions.rs` |
| Résonances | Textes du jeu, chaque valeur retrouvée dans le texte (test) | `gamedata/manual/resonances.json` |
| Bonus de set 2 pièces | Textes du jeu, chaque valeur retrouvée dans le texte (test) | `gamedata/manual/set_bonuses.json` |
| Cumuls perdus en jeu (armes Royales) | Texte du passif cité (test) | `gamedata/manual/stack_overrides.json` |
| Contenu sorti (liste blanche) | Communiqués, historique de publication de GO, confirmation du joueur | `gamedata/released.json` |

## Vocabulaire
| Terme | Source |
|---|---|
| Noms officiels FR/EN des réactions, stats, types d'attaque, libellés de coups | Textes du jeu (`gamedata/manual/terms.json`, chaque entrée cite sa source) |
| Termes sans source française vérifiée (Shattered, Imaginarium Theater, Blessing of the Welkin Moon) | **Laissés en anglais** plutôt qu'inventés |

## Règles du jeu utilisées par l'interface
| Règle | Source |
|---|---|
| Résine originelle : maximum 200 (depuis la 4.7), 1 point / 8 min | Annonce HoYoverse du 2024-05-22, relayée par escapistmagazine.com et destructoid.com |
| Stats de base : 5 % taux CRIT, 50 % DGT CRIT, 100 % recharge | Écran de personnage en jeu ; recoupé par les tests de stats finales |
| Formule DÉF, RÉS | Genshin Optimizer (MIT), formules publiques ; tests chiffrés |

## Réglages (hypothèses du joueur, toujours affichées)
| Réglage | Valeur par défaut | Pourquoi |
|---|---|---|
| Ennemi de référence | niveau 100, RÉS 10 % | Cible de référence usuelle des calculateurs ; affichée à côté de chaque résultat |
| Passifs conditionnels / cumuls | actifs / au maximum | Convention des tableaux communautaires ; chaque ligne concernée le signale ; désactivables |
| Raffinement des armes non possédées | R1 (5★), R5 (3–4★) | Convention des tableaux communautaires ; affiché |
| Réaction d'un membre | aucune | Choisie par le joueur |

## Images des actions (moteur de chronologie)
| Donnée | Source |
|---|---|
| Images de chaque coup et d'annulation (attaques normales, chargées, compétence, déchaînement, chaînes d'état) | `gamedata/frames.json` : relevées dans gcsim (commit 41bfe49, nombres seulement, aucun code copié) par `tools/extract-frames.mjs` ; mesures d'origine citées par personnage (`measuredBy` : feuilles de comptage d'images KQM et vidéos, avec leurs auteurs), 113 personnages sur 114 |
| Durée de la ruée selon la morphologie | gcsim `internal/template/character/stam.go` + morphologie du catalogue gcsim (données du jeu) |
| Recharge entre deux changements de personnage : 60 images | gcsim `pkg/core/player/player.go` (SwapCDFrames) |
| Délai de changement : 1 image | Réglage par défaut de gcsim, affiché comme hypothèse |
| Correspondance coups mesurés ↔ coups du kit | `gamedata/actions.json` par `tools/build-actions.mjs` : automatique seulement si le nombre d'instances est identique ; sinon listé (`unmapped`) ou complété dans `gamedata/manual/actions.json`, qui ne contient aucun nombre, seulement des renvois aux tables mesurées |

## Jauge élémentaire et ICD
| Donnée | Source |
|---|---|
| Taxe d'aura 0,8 ; décroissance D = 875/(4×25U) + 25/8 s par unité, fixée par la 1re application (Pyro mis à jour depuis 3.0) ; modificateurs : Surcharge/Supraconduction 1×, Vaporisation/Fonte fortes 2×, faibles 0,5×, Dispersion/Cristallisation 0,5×, Électrocution 0,4U des deux jauges par seconde ; un déclencheur ne laisse pas d'aura | KQM, « Elemental Gauge Theory » (library.keqingmains.com), citations dans `crates/miga-engine/src/gauge.rs` et tests |
| Réapplication du même élément : la jauge prend la nouvelle valeur taxée (exemples KQM) ; si elle est plus faible, la page ne dit rien → la plus grande est gardée | KQM (exemples) + choix documenté dans DECISIONS.md |
| ICD standard : 3 coups ou 2,5 s, le minuteur remet le compte à zéro, pas l'inverse ; propre à chaque personnage et chaque ennemi | KQM, « Internal Cooldown » |
| Tables des groupes d'ICD (minuteur, séquence d'application, séquence de dégâts) et, par attaque, élément, unités et étiquette/groupe d'ICD | `gamedata/icd.json` : gcsim (données générées du jeu et valeurs littérales, commit 41bfe49), par `tools/extract-icd.mjs` |

## Simulations (gcsim)
| Donnée | Source |
|---|---|
| Moteur de simulation | gcsim officiel, version v2.50.0 (commit b107b5d), `gcsim_windows_amd64.exe`, 37 637 120 octets, SHA-256 7e56578a…c203a ; lancé comme programme séparé |
| Clés connues de gcsim | `gamedata/gcsim_keys.json`, catalogue de gcsim à ce commit |
| Rotations, énergie, ennemi | Configurations publiées de la KQM Sim Database (db.kqm.gg), avec auteur, description et résultat publié ; builds remplacés par ceux du joueur |

## Rotations
| Rotation | Source |
|---|---|
| Skirk / Furina / Escoffier / Vodyanitsa, 21 s | keqingmains.com/q/skirk-quickguide/ (page « Updated for Version 7.1 ») ; DPS partiel, liste de ce qui n'est pas compté affichée |
| Nombre de frappes (×2, ×3) | Annotations des tables de Genshin Optimizer |
| Coups hors terrain (invocations, champs, tourelles) | `gamedata/manual/mechanics.json` : par invocation, images des coups depuis le lancement, intervalle, nombre maximal, remplacement à la relance, variantes de constellation, relevés dans gcsim (commit 41bfe49, faits chiffrés seulement, aucun code copié) et recoupés avec les tables du jeu quand elles existent ; noms FR/EN alignés sur les textes du jeu. Couverture : Escoffier, Furina, Xiangling (Gooba, tornade de feu), Fischl (Oz), Kokomi, Kuki, Lynette, Lauma, Ineffa, Chiori. Nombres de coups recalculés par le moteur, valeurs vérifiées à la main par un test |
| Lame fluide d'Escoffier (1 par rotation) | Texte du jeu + table « Intervalle de lame fluide » (10 s) |
| Furina : × 1,1 à × 1,4 selon les PV consommés | Texte du jeu (cité et testé) ; hypothèse affichée : les 4 membres restent au-dessus de 50 % de PV |
| Skirk : Dépérissement sur 10 coups | Texte du jeu (10 déclenchements) + « toutes les 0,1 s » (texte du jeu) ; écart des coups doubles 12 et 16 images (gcsim) ; hypothèse affichée : 3 failles du néant absorbées |
| Vodyanitsa : cor du printemps | Intervalle (3 s) et durée (16 s) publiés, instant du 1er coup non publié → non compté, DPS « partiel » |

**Le logiciel ne génère aucune rotation.** Une rotation est soit sourcée (titre, lien, date obligatoires, vérifiés par un test : `gamedata/rotations.json`), soit saisie par le joueur. Sans rotation, il n'y a pas de DPS : seulement les dégâts par coup.

## Métriques communautaires
| Métrique | Définition |
|---|---|
| Crit Value (CV) | 2 × Taux CRIT + DGT CRIT des sous-stats d'artefacts (métrique communautaire, affichée sous son nom anglais) |

## Liens externes
« Vidéos de cette équipe » ouvre une **recherche** YouTube dans le navigateur : ces vidéos ne sont pas vérifiées par M.I.G.A., et c'est écrit sous le bouton.
