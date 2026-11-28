# Validation

Plan détaillé : `ENGINE_DESIGN.md` §8.

| Niveau | Référence (développement seulement) | Tolérance |
|---|---|---|
| Formules unitaires | Exemples chiffrés sourcés (wiki, documents communautaires) | exact à 1e-6 près |
| A — stats et coup isolé | Genshin Optimizer, builds figés | 0,1 % |
| B/C — rotation | gcsim lancé à part (aucune copie de code) | 3 % du DPS d'équipe (initial) |


## Résultats
| Élément | Test | Référence | Statut |
|---|---|---|---|
| Stats de base personnage | Bennett niv. 90 : PV 12 397, ATQ 191, DÉF 771, Recharge 26,7 % | Écran de personnage en jeu (valeurs publiées) | ✅ exact |
| Stats d'arme | Lame de la Voûte d'Azur niv. 90 : ATQ 608, Recharge 55,1 % | Écran d'arme en jeu | ✅ exact |
| Stats finales (couche 1) | Build calculé à la main (arme, passif R1, 2 artefacts, bonus 2 pièces) | Calcul manuel | ✅ exact |
| Bonus de set 2 pièces | 65 entrées, chaque valeur retrouvée dans le texte du jeu | Textes localisés | ✅ |
| Réactions classiques | Multiplicateur de niveau 80/90, bonus de maîtrise, Surcharge, Hyperfloraison, Intensification, RÉS, DÉF | Genshin Optimizer (MIT) + valeurs publiées | ✅ |
| Kits de base (couche 3) | 1 893 coups sur 129 personnages ; toutes les références de lignes valides ; multiplicateurs de Bennett niv. 1 (44,55 % / 137,6 % / 232,8 %) | Valeurs affichées en jeu | ✅ |
| Dégâts d’un coup | Compétence de Bennett recalculée à la main (ATQ, DÉF niv. 90 vs 100, RÉS 10 %, CRIT) ; bonus C3/C5 | Calcul manuel | ✅ |
| Buffs d’armes/sets (couche 4) | Ancien rituel royal 2p/4p, Chasseur de la Maréchaussée 3 cumuls, Épée de brume purificatrice R1, armes Royales sans cumuls | Textes des effets | ✅ |
| Comparateur d’armes (plausibilité) | Voyageur Cryo : Plume hivernale 96,4 % vs Lame exaphane R3 | Icy Veins (97–98 % vs Exaphane R5) | ≈ cohérent |
| Réactions Lunaires / Stellar | — | Aucune source primaire | ⛔ non vérifié : aucun chiffre affiché |

À faire : comparer des dégâts réels en jeu (écran de dégâts sur un mannequin) pour 2–3 coups, et les stats finales de quelques personnages du compte réel à l'écran du jeu (demande à l'utilisateur).

## Écarts connus
_Aucun._
