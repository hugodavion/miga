# Guide du joueur

M.I.G.A. lit l'export de ton compte Genshin Impact, le fait simuler par gcsim (le simulateur
de combat de la communauté) et te dit ce que ça donne avec **tes** personnages, armes et
artefacts. Tout se passe sur ton PC.

## 1. Exporter ton compte
M.I.G.A. lit un fichier JSON au format **GOOD** (versions 1 à 3), le format commun des
outils de la communauté, et les extensions de **Leyline** (résine, Profondeurs spiralées,
équipes enregistrées…). Exporte ton compte depuis l'outil que tu utilises, puis glisse le
fichier sur l'accueil de M.I.G.A. ou choisis-le.

Ce qui est lu : personnages, armes, artefacts et, s'ils sont là, les compteurs du compte.
Ce qui n'est jamais lu : UID, pseudo, signature. Si l'export contient une incohérence
(personnage en double, valeur hors des limites du jeu…), M.I.G.A. la corrige et te le dit
dans « Détails de l'import », en bas de l'accueil.

## 2. Préparer gcsim (une seule fois)
L'accueil te guide en quatre étapes ; « Mes équipes » les fait :
1. **Ton export** : importé.
2. **gcsim** : le programme officiel (environ 36 Mo) est téléchargé depuis sa page GitHub
   avec ton accord. Sa taille et son empreinte SHA-256 sont vérifiées avant toute
   utilisation ; un fichier qui ne correspond pas est supprimé.
3. **Rotations** : les équipes publiées par la communauté (KQM Sim Database) sont récupérées
   à ta demande et gardées sur ton PC. Aucune donnée de ton compte n'est envoyée.
4. **Analyse** : gcsim rejoue chaque rotation publiée que tu peux jouer, avec tes builds.
   Quelques minutes ; tu peux annuler.

## 3. Les écrans
Touches : **1**, **2**, **3** pour changer d'écran ; flèches dans les listes et la grille,
Entrée pour ouvrir, Échap pour fermer une fiche.

**Accueil**
- L'état du compte **tel qu'exporté** (résine, étoiles des Profondeurs spiralées et du
  théâtre, monnaie du royaume…) : ce sont les valeurs du fichier, au moment de l'export.
- Ta meilleure équipe et ton top 5 selon gcsim, et des paires d'équipes sans personnage en
  commun pour les Profondeurs spiralées.
- Ce que gcsim ne sait pas encore simuler sur ton compte (un personnage trop récent, par
  exemple) : ces équipes ne sont pas classées plutôt que mal calculées.

**Mes équipes**
- Le classement de tes équipes par **ton** DPS, à 1 cible ou à plusieurs.
- Le détail d'une équipe : qui fait les dégâts, réactions, auras, ce qui freine l'équipe
  (énergie, temps de recharge…), comparaison avec les builds de l'auteur de la rotation ou
  avec une autre de tes équipes, et la configuration gcsim exacte, à copier.
- En tête du détail, la **source** : version de gcsim, nombre de combats, lien vers la rotation
  sur la base KQM, et « Voir dans le visualiseur gcsim » : gcsim rejoue l'équipe avec tes
  builds et ouvre sa page gcsim.app/local, qui lit le résultat sur ton PC (chronologie, chaque
  coup d'un combat).
- Des **tests mesurés** sur cette équipe : meilleure arme possédée, artefacts pièce par
  pièce, sets complets (4 pièces, 2 + 2), et ce qu'apporte chaque amélioration (une aptitude
  +1, le niveau 90). Sous chaque conseil, « Pourquoi ? » montre ce que gcsim mesure avant et
  après : DPS de chacun, attentes (énergie, temps de recharge), stats finales.
- Une arme sous le niveau 90 est testée telle que dans ton inventaire ; sa mesure montée au
  niveau 90 est affichée à part.

**Mes personnages**
- Chaque personnage tel qu'exporté, ses stats finales calculées par gcsim et le test de ses
  armes dans sa meilleure équipe.

**À propos** : versions, licences, mises à jour (rotations, gcsim, M.I.G.A.) et dossier de
l'appli (le journal d'erreurs `miga.log` s'y trouve).

## 4. D'où vient chaque chiffre
| Ce que tu vois | Source |
|---|---|
| Niveaux, constellations, aptitudes, armes, artefacts, compteurs du compte | Ton export, tel quel |
| Noms officiels, éléments, raretés, stats principales d'artefact | Données du jeu (Genshin Optimizer, version indiquée dans « À propos ») |
| Rotations, DPS publié | KQM Sim Database (bouton « Rotation sur la base KQM ») |
| DPS, dégâts par personnage, réactions, auras, attentes, stats finales | gcsim, avec tes builds |
| Gains d'une arme, d'un artefact, d'un set, d'une amélioration | Différence entre deux mesures gcsim |

M.I.G.A. ne calcule rien lui-même : pas de score, pas de note, pas d'estimation. Quand rien
de certain n'est disponible, l'appli ne dit rien plutôt que de deviner.

## 5. Lire une mesure
- **Nombre de combats** : chaque DPS est une moyenne sur des combats simulés (30 pour
  classer, 1 000 pour confirmer). Plus il y en a, plus la mesure est précise.
- **Marge ±** : l'intervalle où la vraie valeur a 95 % de chances de se trouver (survole « marge » dans l'appli). Un gain plus petit que sa marge est
  affiché « Pas de différence mesurable » : ce n'est pas un conseil. Chaque résultat commence par son verdict : « Gain mesuré », « Pas de différence mesurable » ou « Perte mesurée ».
- **Rotation publiée, cible de niveau 100** : les équipes sont jouées comme leur auteur les a
  publiées, contre la cible de la rotation, pas contre les ennemis du moment. Ton jeu réel
  peut différer.
- **Graphiques de gain** : la ligne « Actuel » est ton build tel qu'exporté ; chaque barre va
  jusqu'au gain mesuré, et le trait qui la traverse montre la marge. Si ce trait coupe la
  ligne « Actuel », il n'y a pas de différence mesurable (barre grise).
- **Meilleur trouvé, pas optimum** : pour les artefacts et les sets, il y a trop de
  combinaisons pour toutes les simuler. M.I.G.A. montre le meilleur assemblage que ses
  mesures ont trouvé, jamais « le meilleur possible ».
