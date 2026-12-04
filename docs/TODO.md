# Choses à faire

_Établie le 2026-11-30, à tenir à jour (cocher, ajouter, retirer). Le but et la règle « certain ou rien » sont dans `PLAN.md` ; l'historique dans `PROGRESS.md`._

Chaque point indique **pourquoi**, **la source certaine** qui le rend possible, **quand c'est fini** et un **effort** estimé (S : moins d'une heure, M : quelques heures, L : une journée ou plus). Un point sans source certaine reste en « À étudier » et n'est pas codé.

Ordre conseillé : 1 → 2 → 3 → 4. Les sections 5 et 6 se font au fil de l'eau.

---

## 1. Valider ce qui existe

- [ ] **1.1 Tester l'appli installée** (M)
  Pourquoi : seul l'aperçu de l'interface a été vu, jamais l'appli construite.
  Comment : `cd app && npx tauri build`, installer, puis parcours complet sur un PC sans gcsim : import, installation de gcsim, récupération des rotations, analyse, fiches, simulation précise, changement de langue, redémarrage (compte et analyse retrouvés).
  Fini quand : chaque étape marche, le curseur et les polices s'affichent (politique de sécurité), aucune fenêtre de console ne s'ouvre.
  _En cours (2026-12-04)_ : installateur reconstruit (`target/release/bundle/nsis/MIGA_0.1.0_x64-setup.exe`, 4,1 Mo) après les vagues de finition (hub perso 5 onglets ×4 plus rapide, favoris ★, filtres persistants, résine estimée, CV artéfacts, écritures atomiques et gestion du cache). Reste le parcours complet manuel sur une machine vierge.

- [x] **1.2 Relancer l'analyse de ton compte** (S)
  Pourquoi : le format d'analyse est passé à 7 (auto-équipement KQM, sauvetage ER `insufficient_energy`, filtrage deadlocks/constellations, mode Potentiel niv. 90 · 9/9/9).
  Fini quand : « Mes équipes » n'affiche plus « analyse périmée ».
  _Fait (2026-12-04)_ : vérifié de bout en bout sur le compte réel (`real-account-2026-11-27.json`) : 849 compositions classées, `Skirk · Furina · Mona · Escoffier` n° 1 à 147 019 DPS, 435 équipes débloquées en ER, 0 deadlock.

- [ ] **1.3 Comparer les stats gcsim à l'écran en jeu** (S)
  Pourquoi : clôt la phase « Confiance ».
  Source : la fiche de personnage en jeu.
  Comment : 3 à 4 personnages, avec arme et sets à effet permanent. Comparer PV, ATQ, DÉF, maîtrise, taux CRIT, DGT CRIT, recharge et bonus élémentaire avec la fiche gcsim de l'appli.
  Fini quand : écarts nuls (à l'arrondi près) ou expliqués par un effet listé dans la note de la fiche (bonus d'équipe, effet déclenché en combat).

- [x] **1.4 Décider du sort des images d'Itto** (S, décision)
  Pourquoi : ce sont des images de HoYoverse, commitées dans un dépôt pour l'instant sans dépôt distant.
  Options : les garder si le dépôt reste privé ; sinon les sortir du dépôt et les charger depuis un dossier local, avec un logo de remplacement maison.
  _Fait (2026-12-03)_ : images et curseurs Itto retirés du dépôt, remplacés par un emblème SVG oni original (`OniMark` dans `Icons.tsx`) et les curseurs système. `leyline-*.json` ajouté au `.gitignore` et export déplacé dans `fixtures/private/`.

- [x] **1.5 Afficher les avertissements d'import** (S)
  Pourquoi : l'import répare l'export (doublons, valeurs hors limites, emplacements, slots et stats inconnus, format plus récent) mais aucun écran ne le dit.
  Source : `ImportWarning` de `crates/miga-account`.
  Fini quand : la section « Détails de l'import » de l'accueil liste chaque réparation en clair (FR/EN).
  _Fait (2026-11-30)_ : les corrections de l'import s'affichent sur l'accueil (résumé visible, détail dans « Détails de l'import »).

## 2. Défauts et manques connus

- [x] **2.1 Lister ce que gcsim ne sait pas simuler sur ton compte** (S)
  Pourquoi : un personnage absent de gcsim (ex. Vesna en v2.50.0) ne se découvre qu'en ouvrant sa fiche.
  Source : `gamedata/gcsim_keys.json` (catalogue de la version épinglée) comparé à l'export.
  Fini quand : l'accueil et « Mes personnages » signalent les personnages, armes et sets inconnus de gcsim, avec la version de gcsim.
  _Fait (2026-11-30)_ : l'accueil liste ce que gcsim ne connaît pas (sur le compte de test : Vodyanitsa, Kachina, Vesna en v2.50.0) ; les cartes concernées sont marquées « non simulable ». Un personnage sans arme est désormais aussi un blocage explicite.

- [x] **2.2 Bouton « Annuler » pendant l'analyse** (M)
  Pourquoi : environ une minute sans pouvoir arrêter ; les processus gcsim continuent si l'appli est fermée en cours.
  Comment : drapeau d'arrêt lu par les travailleurs de `analysis::analyze`, processus gcsim tués, analyse précédente conservée.
  Fini quand : l'annulation rend la main en moins de 2 s, sans fichier d'analyse à moitié écrit.
  _Fait (2026-11-30)_ : bouton « Annuler » pendant l'analyse ; les processus gcsim en cours sont arrêtés et l'analyse précédente est gardée.

- [x] **2.3 Ne resimuler que ce qui a changé** (M)
  Pourquoi : après un nouvel export avec un seul personnage modifié, tout est rejoué (61 s).
  Comment : garder chaque résultat avec l'empreinte de sa configuration exacte (rotation + builds des 4 membres + version de gcsim) ; ne relancer que les configurations nouvelles.
  Fini quand : une nouvelle analyse sans changement prend quelques secondes, et donne les mêmes résultats qu'une analyse complète.
  _Fait (2026-11-30)_ : chaque mesure est gardée par configuration gcsim exacte (`measured.json`), dépassements de temps compris. Vérifié sur le compte de test : deuxième analyse en 0 s au lieu de 61 s, 172 configurations reprises, classement identique.

- [x] **2.4 Confirmer automatiquement le haut du classement** (M)
  Pourquoi : le classement repose sur 30 combats ; deux équipes à moins d'une dispersion l'une de l'autre peuvent être inversées.
  Source : gcsim, 1 000 combats.
  Fini quand : les équipes dont l'intervalle chevauche celui d'une voisine sont rejouées à 1 000 combats, et le classement l'indique (« confirmé à 1 000 combats »).
  _Fait (2026-12-01)_ : sans seuil statistique : les 10 premières compositions sont toujours rejouées à 1 000 combats (réutilisées si inchangées). Compte de test : analyse 70 s au lieu de 61 s, ordre du haut du classement inchangé ; en-tête « les 10 premières sont confirmées à 1 000 combats ».

- [x] **2.5 Rotations multi-cibles** (M)
  Pourquoi : les configurations publiées à plusieurs cibles sont ignorées.
  Source : `summary.target_count` de la base KQM, DPS par cible de gcsim.
  Fini quand : une section séparée les classe par DPS par cible, sans les mélanger aux mono-cible.
  _Fait (2026-12-01)_ : les rotations publiées à plusieurs cibles (270 dans la base, surtout à 2) sont analysées et classées à part, un classement par nombre de cibles (sélecteur « 1 cible · 2 cibles… » dans « Mes équipes ») ; DPS par cible = total gcsim ÷ nombre de cibles (vérifié : rotation publiée rejouée telle quelle, 159 921 au total = 2 × 80 035 publiés). Les 3 meilleures de chaque groupe multi-cibles sont confirmées à 1 000 combats. L'accueil reste mono-cible. Compte de test : 2 équipes à 2 cibles seulement, dont Xiao · Faruzan bloquée (Faruzan attend sa compétence 79 s sur 90), ce que gcsim mesure et que l'appli montre dans « Ce qui te freine ».

- [x] **2.6 Voir la configuration gcsim exacte** (S)
  Pourquoi : transparence ; le joueur peut vérifier ce qui a été simulé.
  Fini quand : le détail d'une équipe permet de copier la configuration gcsim générée avec ses builds.
  _Fait (2026-11-30)_ : bouton « Voir la configuration gcsim » dans le détail d'une équipe, avec « Copier ».

- [x] **2.7 Journal d'erreurs local** (S)
  Pourquoi : diagnostiquer un échec de gcsim ou d'import sans capture d'écran.
  Fini quand : les erreurs sont écrites dans un fichier du dossier de l'appli, avec un bouton « Ouvrir le dossier ».
  _Fait (2026-12-01)_ : erreurs d'import et de gcsim notées dans miga.log (dossier de l'appli, repart à zéro après 1 Mo) ; bouton « Ouvrir le dossier de l'appli » dans « À propos ».

- [x] **2.8 Écran « À propos »** (S)
  Fini quand : il affiche les versions de l'appli, de gcsim, des données du jeu (commit Genshin Optimizer) et la date des rotations, avec les licences.
  _Fait (2026-11-30)_ : boîte « À propos » (versions de l'appli, de gcsim, des données du jeu, date des rotations, licences).

- [x] **2.9 Signaler les rotations sans durée publiée** (S)
  _Fait (2026-12-01)_ : les rotations récupérées par une ancienne version n'ont pas la durée de combat publiée (combats de 90 s partout) ; « Mes équipes » le signale avec un bouton de mise à jour.

## 3. Nouvelles fonctions (chaque conseil est un écart mesuré par gcsim)

Méthode commune : rejouer la rotation publiée de l'équipe avec une seule chose changée (arme, artefacts, set, niveau), tri à 30 combats, confirmation à 1 000. Le gain affiché est la différence mesurée, avec sa dispersion. Aucun poids ni score maison.

- [x] **3.1 Meilleure arme possédée** (M)
  Source : armes de l'export, gcsim.
  Comment : pour chaque personnage de tes meilleures équipes, essayer chaque arme possédée de son type, au niveau et au raffinement exportés.
  Fini quand : « Arme : X au lieu de Y, +n DPS (+p %) dans l'équipe Z » apparaît sur la fiche et dans le détail de l'équipe ; une arme portée par un autre membre de l'équipe n'est pas proposée.
  _Fait (2026-12-01)_ : bouton « Tester mes armes » dans le détail d'une équipe (`miga-gcsim::optimize`). Chaque arme possédée et portable est essayée (meilleur exemplaire, jamais celui d'un coéquipier, en indiquant qui la porte), à 30 combats ; l'arme actuelle et la meilleure autre sont confirmées à 1 000 combats, gain affiché avec son intervalle à 95 % ; un écart plus petit que cet intervalle est dit « pas de différence mesurable ». Compte de test : Condamneur R1 au lieu d'Ossature du dragon R2 pour Mavuika, +3 010 DPS (± 286) dans Mavuika · Furina · Xilonen · Bennett ; environ 8 s par équipe. Fiche du personnage (2026-12-01) : même test lancé dans sa meilleure équipe de l'analyse en cours (1 cible), équipe nommée, seul ce personnage affiché ; sans analyse à jour, la fiche dit de la lancer.

- [x] **3.2 Répartition des artefacts** (L)
  Source : inventaire d'artefacts de l'export, gcsim.
  Comment : pour une équipe, réaffecter les artefacts possédés entre ses membres (un artefact porté une seule fois), en respectant les sets à 2 ou 4 pièces ; recherche guidée par les mesures gcsim, puis confirmation.
  Fini quand : la nouvelle répartition est listée pièce par pièce avec son gain mesuré.
  _Fait (2026-12-01)_ : « Tester mes artefacts » dans le détail d'une équipe. Chaque artefact 5★ possédé est essayé dans chaque emplacement de chaque membre (jamais ceux d'un coéquipier) à 30 combats ; les meilleurs changements sont appliqués un par un et mesurés à 1 000 combats sur le build déjà modifié, gardés seulement au-delà de 3 écarts-types (beaucoup de comparaisons à la fois). Le total d'ensemble est mesuré, interactions de sets comprises. Ce n'est pas la répartition optimale : l'appli dit « changements mesurés ». Compte de test : ta meilleure équipe +6 124 DPS (106 587 → 112 710) avec 4 pièces, environ 1 min. Leçon : pris isolément, 3 changements gagnaient chacun ~+300 mais cassaient ensemble un set 4 pièces (−8 332) ; d'où la mesure en cumulé.

- [x] **3.3 Choix des sets** (M)
  Note (2026-12-01) : en partie couvert par 3.2, qui mesure les changements de set pièce par pièce ; reste le passage complet d'un set à un autre (plusieurs pièces à la fois).
  Source : pièces possédées, gcsim.
  Fini quand : pour chaque personnage, les sets réalisables avec l'inventaire sont classés par gain mesuré.
  Fait : `optimize/sets.rs` + bloc « Sets complets ». Pour chaque membre, chaque set 4 pièces assemblable (pièces 5★ dans 4 emplacements, jamais celles d'un coéquipier) est mesuré porté ; pièce par emplacement choisie par sa mesure seule, 5e emplacement = pièce actuelle (chaque emplacement laissé mesuré si le set couvre les 5) ; 3 meilleurs confirmés à 1 000 combats. Compte de test, meilleure équipe : 924 builds en 56 s ; Skirk en Emblème +6 179 ± 190.
  2 + 2 (2026-12-01) : bonus 2 pièces de chaque set mesuré seul (config gcsim sans les bonus du membre + ce seul bonus ; sert uniquement à choisir), puis toutes les paires des 6 meilleurs mesurées en vrais builds, chaque répartition des 4 emplacements ; 3 meilleurs 2 + 2 confirmés à 1 000 combats. Compte de test, meilleure équipe : 124 s ; Skirk en Noblesse (2) + Scarlet Proof (2) +9 716 ± 187, au-dessus de l'Emblème 4 pièces (+6 126).

- [x] **3.4 Paires d'équipes pour l'Abîme** (M)
  Source : classement gcsim.
  Fini quand : les meilleures paires sans personnage commun sont proposées, triées par le plus faible des deux DPS (les deux moitiés doivent tenir).
  _Fait (2026-12-01)_ : section « Deux équipes pour l'Abîme » de l'accueil : paires du classement mono-cible sans personnage commun (les Voyageurs comptent pour un seul personnage), triées par la plus faible des deux ; tri exact des mesures gcsim, avec la mention qu'elles sont faites contre une cible niveau 100, pas sur les ennemis de la période. Compte de test : Skirk · Furina · Mona · Escoffier + Mavuika · Bennett · Neuvillette · Xilonen, la plus faible à 89 705 DPS.

- [x] **3.5 Progression** (M)
  Source : export, gcsim.
  Fini quand : pour chaque membre des meilleures équipes, le gain mesuré d'un niveau d'aptitude ou de personnage de plus est listé. Le coût en ressources n'est ajouté que s'il a une source certaine.
  _Fait (2026-12-01)_ : section « Progression » du détail d'une équipe : chaque membre, une amélioration à la fois (aptitude +1 jusqu'à 10, personnage niveau 90, arme niveau 90), mesurée à 1 000 combats face au build actuel, avec son intervalle à 95 % (« pas de différence mesurable » sinon). Sans coût en ressources (pas de source certaine). Compte de test, meilleure équipe : seul le déchaînement de Neuvillette 7 → 8 rapporte un gain mesurable (+311 ± 217).

- [x] **3.6 Comparer deux équipes** (S)
  Fini quand : deux équipes du classement s'affichent côte à côte (DPS, dégâts par personnage, mesures gcsim).
  _Fait (2026-12-01)_ : section « Comparer avec une autre équipe » du détail : deux équipes du même classement côte à côte (DPS, part de chaque personnage, réactions, éléments) et l'écart avec son intervalle à 95 %.

- [x] **3.7 Mises à jour en un clic** (L)
  Pourquoi : chaque version du jeu change les données ; gcsim et la base KQM évoluent.
  Comment : rotations (base KQM) d'un bouton ; nouvelle version de gcsim proposée, avec sa taille et son empreinte affichées et vérifiées ; données du jeu par paquet signé.
  Fini quand : tout se met à jour sans réinstaller, avec les versions affichées.
  Fait : « À propos » → Mises à jour. Rotations d'un bouton. gcsim : dernière version lue sur GitHub (taille et SHA-256 publiés), installée puis adoptée seulement si le combat de référence (`compat.rs`) redonne exactement ce que M.I.G.A. lit ; catalogue des clés (`pkg/catalog/*.dm.go`) téléchargé et mis en cache pour la version adoptée (`keys-<tag>.json`, repli sur le catalogue embarqué sinon) ; retour à v2.50.0 possible ; mesures rangées par version. Appli + données : updater Tauri signé, actif dès que la clé et l'adresse sont fournies à la construction (`docs/RELEASING.md`).
  Reste (toi) : créer le dépôt GitHub et la clé de signature, puis publier une première version selon `docs/RELEASING.md`.

## 4. À étudier avant de coder (décision de ta part)

- [ ] **4.1 Extraction du compte par lecture réseau** (abandonnée / remplacée par dossier surveillé)
  Décision (2026-12-03) : non prioritaire / déconseillée (risque CGU HoYoverse, droits admin `pktmon` / SmartScreen, coût de maintenance à chaque patch). Alternative retenue : rester sur l'import GOOD / Leyline et, si besoin, ajouter un dossier surveillé pour recharger automatiquement un nouvel export.

- [ ] **4.2 Vœux** (étude S)
  Pas de source certaine pour l'instant. Seule piste admise : la valeur d'un personnage ou d'une constellation pour ton compte, mesurée par gcsim, et les probabilités officielles publiées par HoYoverse.

- [x] **4.3 Ouvrir une simulation dans le visualiseur gcsim.app** (étude S)
  Attention : envoie la configuration (tes builds) à un service externe. À ne proposer qu'avec ton accord explicite à chaque envoi.
  Fait (voir 8.13) : par le mode local officiel de gcsim (`-s`), rien n'est envoyé par M.I.G.A. ; confirmation à chaque lancement.

## 5. Qualité du code

- [x] **5.1 Tests de l'interface** (M)
  Aujourd'hui aucun test côté interface. Ajouter Vitest pour `errorText`, `num`, les correspondances de noms, et un test de rendu des 3 écrans avec un export synthétique.
  Fait : Vitest + jsdom, 15 tests (aides, textes, rendu des 3 écrans avec un export synthétique).

- [x] **5.2 Découper le pont gcsim** (S)
  `app/src-tauri/src/gcsim_cmd.rs` (430 lignes) et `crates/miga-gcsim/src/lib.rs` (550 lignes) : séparer configuration, résultats et commandes en modules plus petits.
  Fait : `gcsim_cmd/` (mod, simulate, advice, analysis) et `miga-gcsim` (config, result, profile, analysis, run, optimize/).

- [x] **5.3 Organiser les styles** (S)
  `app/src/style.css` (400 lignes) : regrouper par écran, retirer les animations jamais utilisées, nommer les couleurs restantes en variables.
  Fait : `app/src/styles/` (base, teams, home, roster, about), règles et animations inutilisées retirées.

- [x] **5.4 Typage des textes** (S)
  Les clés dynamiques (`rx_`, `stat_`, `ele_`, `slot_`…) ne sont pas vérifiées à la compilation : les typer ou les tester, pour qu'aucune clé manquante n'affiche un identifiant brut.
  Fait : `strings.test.ts` vérifie chaque clé construite à l'exécution dans les deux langues.

- [x] **5.5 Tests sur d'autres exports** (S)
  Exports synthétiques au format d'Inventory Kamera, d'Irminsul et de GOOD v1/v2, avec leurs particularités (Voyageur, personnages sans arme, artefacts non équipés).
  Fait : `crates/miga-account/tests/exporters.rs` (GOOD v1, v3 avec champs en plus et sous-stats inactives, champs absents, en-tête seul).

- [ ] **5.6 Données du jeu 7.3** (S, à la sortie)
  Suivre `docs/UPDATING.md` dès que Genshin Optimizer publie la 7.3 ; mettre à jour `released.json` avec ses preuves.

## 6. Interface et confort

- [x] **6.1 Premier lancement guidé** (S)
  Un seul parcours : importer, installer gcsim, récupérer les rotations, analyser, avec l'étape en cours mise en avant sur l'accueil.
  Fait : tant qu'il n'y a pas de classement, l'accueil montre les 4 étapes (export ✓, gcsim, rotations, analyse) avec l'étape suivante mise en avant et un bouton vers « Mes équipes » ; même mise en avant sur « Mes équipes ». Les étapes attendent l'état réel de gcsim avant de s'afficher.

- [x] **6.2 Navigation au clavier** (S)
  Flèches haut et bas dans le classement et la grille de personnages, Entrée pour ouvrir.
  Fait : flèches dans le classement, le top 5 de l'accueil et la grille de personnages (Haut/Bas vers la ligne voisine, Gauche/Droite, Début/Fin), Entrée ouvre ; contour or au focus clavier.

- [x] **6.3 Relire la version anglaise** (S)
  Tous les textes EN, et la cohérence du vocabulaire officiel.
  Fait : termes officiels anglais (Normal Attack, Elemental Skill, Elemental Burst, Stamina, Lv., Parametric Transformer, Spiral Abyss) ; « Profondeurs spiralées » en français d'après `terms.json` au lieu d'« Abîme ». Imaginarium Theater et Welkin Moon restent en anglais en français faute de source vérifiée.

- [x] **6.4 Largeur minimale** (S)
  Vérifier les 3 écrans à 1000 × 640 (taille minimale de la fenêtre) : pas de texte coupé, barre de navigation sans chevauchement.
  Fait : à 1000 × 640, le détail d'une équipe passait sous les 111 équipes (largeurs de base réduites), « 32/36 » débordait de sa tuile (taille adaptée à la fenêtre), l'étape avec bouton était écrasée. Contrôle automatique : aucun texte coupé ni défilement horizontal sur les 3 écrans, FR et EN.

- [x] **6.5 Indicateurs de chargement** (S)
  Squelettes ou états « en cours » cohérents sur les 3 écrans (stats gcsim, analyse, simulation précise).
  Fait : un même indicateur « Chargement… » (accueil, « Mes équipes », fiche) ; plus d'écran vide ni d'étape affichée avant de connaître l'état.

## 7. Documentation

- [x] **7.1 Alléger `docs/PROGRESS.md`** (S)
  Il garde l'historique de l'ancien moteur : le résumer en quelques lignes, l'historique complet reste dans git.
  Fait : 224 → 60 lignes (chemin parcouru, ce que fait l'appli, mesures du compte de test, vérifications, à vérifier).

- [x] **7.2 Guide du joueur** (S)
  Une page courte : exporter son compte, ce que montre chaque écran, d'où vient chaque chiffre.
  Fait : `docs/GUIDE.md` (export, préparation de gcsim, écrans et touches, source de chaque chiffre, lire une mesure), relié depuis le README.

## 8. Lisibilité, visuels et confiance (retour du 2026-12-01 sur l'appli installée)

Constat du joueur : page peu lisible (trop petit, éparpillé, « ± » incompris), liste de
gauche qui défile avec toute la page, pas assez visuel, et des chiffres qui peuvent passer
pour de l'intox faute de source ou d'explication visibles.

### A. Structure et fluidité
- [x] **8.1 Zones qui défilent séparément** (M)
  « Mes équipes » : en-tête et filtres fixes, liste à gauche avec son propre défilement,
  détail à droite avec le sien (aujourd'hui tout défile dans un seul conteneur). Liste
  virtualisée (seules les lignes visibles sont dessinées) pour rester fluide à 100+ équipes.
  Même principe pour « Mes personnages » (grille | fiche).
  Fait : « Mes équipes » remplit la fenêtre ; la liste (largeur fixe) et le détail défilent chacun de leur côté, la page ne défile plus ; toutes les équipes dans la liste, dessinées par le navigateur seulement quand elles deviennent visibles (content-visibility) au lieu de pages de 25. La fiche personnage avait déjà son propre défilement.
- [x] **8.2 Détail d'une équipe en onglets** (M)
  Aujourd'hui 8 sections empilées. Onglets : Vue d'ensemble · Armes · Artefacts · Sets ·
  Progression · Comparer · Configuration gcsim. L'onglet garde sa place quand on change
  d'équipe.
  Fait : onglets Vue d'ensemble · Armes · Artefacts · Sets · Progression · Comparer · Config gcsim, barre collée en haut du détail, flèches du clavier ; l'onglet ouvert reste le même d'une équipe à l'autre et d'une page à l'autre (session).
- [x] **8.3 Résultats des tests gardés** (S)
  Armes, artefacts, sets, progression : aujourd'hui perdus dès qu'on change de page (état
  de l'écran). Les garder sur disque par équipe et par version de gcsim, et les réafficher
  avec leur date ; périmés si le compte ou gcsim change.
  Fait : magasin commun (app/src/advice.ts) : résultat, test en cours et progression gardés en changeant d'onglet ou de page ; chaque résultat est aussi enregistré sur disque (advice-<test>-<version gcsim>.json) avec l'empreinte des builds et des rotations, relu au retour et affiché avec sa date ; ignoré si le compte, les rotations ou gcsim ont changé. Bouton « Refaire la mesure ».

### B. Lisibilité
- [x] **8.4 Taille et contraste du texte** (S)
  Petit texte à 0,82 rem souvent en gris cendre : passer à 0,9 rem minimum, contraste
  vérifié (WCAG AA) pour tout texte utile ; le gris réservé aux précisions secondaires.
  Fait : petit texte 0,82 → 0,92 rem, étiquettes en capitales au moins 0,8 rem ; le gris cendre de la palette (#ab9b97) garde un contraste d'environ 6,4:1 sur le fond (AA). Méthodes des tests repliées sous « Comment c'est mesuré ? ».
- [x] **8.5 Lignes du classement plus nettes** (S)
  « Cristallisation 26 / par combat » sur trois lignes : une seule ligne « Cristallisation
  26/combat » ; noms sur une ligne quand la place le permet ; DPS et rang alignés.
  Fait : une ligne par équipe = noms + DPS avec son unité, puis « Gel 53 · Cristallisation 11 /combat » sur une seule ligne, puis la barre.
- [x] **8.6 Le « ± » expliqué** (S)
  Écrire « marge ± 417 » avec une infobulle (« 95 % de chances que la vraie valeur soit dans
  cette marge, d'après N combats ») et un rappel dans le guide. Verdict en tête de chaque
  résultat : « Gain mesuré » / « Pas de différence mesurable » / « Perte mesurée »
  (déjà décidé par l'intervalle, seulement mieux montré).
  Fait : un seul sens pour ± dans toute l'appli, « marge ± x » = marge à 95 % de la moyenne (avant, l'en-tête et l'accueil montraient l'écart-type des combats), expliquée au survol et sous chaque résultat ; pastilles « Gain mesuré » / « Pas de différence mesurable » / « Perte mesurée » sur les armes, artefacts, sets et la progression.

### C. Visuels
- [x] **8.7 Graphiques des mesures gcsim** (M)
  DPS par personnage (barres), dégâts par élément (anneau), réactions et auras (barres),
  attentes par personnage (barres). Chiffres exacts au survol ; aucune donnée ajoutée.
  Fait : `app/src/charts.tsx` (HTML/CSS + un anneau SVG, sans bibliothèque) ; chaque valeur
  exacte est écrite à côté de sa barre. Réactions, part amplifiée, auras, attentes en barres ;
  dégâts par élément en anneau.
- [x] **8.8 Gains des tests en barres** (M)
  Armes, artefacts, sets, progression : barres horizontales du DPS d'équipe, avec la marge
  dessinée (barre d'erreur) et l'actuel repéré ; on voit d'un coup d'œil ce qui dépasse la
  marge.
  Fait : barres centrées sur « Actuel » (gain par rapport au build exporté), moustache =
  marge à 95 % de l'écart ; dorée si gain mesuré, rouge si perte, grise sinon (mêmes règles
  que les pastilles). Armes (6 meilleures autres), artefacts, sets confirmés, progression.
- [x] **8.9 Comparaison de deux équipes côte à côte** (S)
  Barres jumelles (DPS, par personnage, réactions) au lieu d'une phrase.
  Fait : barres jumelles du DPS et des réactions par combat. Les personnages diffèrent d'une
  équipe à l'autre : leur part reste dans chaque colonne.
- [ ] **8.10 Images du jeu** (étude S, décision)
  Portraits, icônes d'armes et de sets rendraient l'appli plus parlante. Avant tout : source
  et droits (images de HoYoverse ; voir ce que les outils de la communauté font et sous
  quelle licence). Sans source sûre, on n'en met pas.
  Étude (2026-12-03) : les règles de HoYoverse connues par la presse autorisent l'usage
  personnel non commercial et, sous conditions, les produits de fans ; aucun texte trouvé ne
  traite d'un logiciel distribué qui embarque les images. Les outils de la communauté
  (Genshin Optimizer…) les extraient du jeu sans licence explicite. **Décision à prendre** :
  rester sans images (actuel), ou lire les règles officielles de HoYoLAB et demander, avant
  toute image.

### D. Confiance : montrer d'où vient chaque chiffre et pourquoi
- [x] **8.11 « Pourquoi ce gain ? »** (M)
  Pour chaque conseil, montrer ce que gcsim mesure de différent avant / après : DPS par
  personnage, attentes (énergie, temps de recharge), stats finales du membre (ex. Recharge
  d'énergie). Cas à vérifier en premier : Escoffier, Lance de Favonius R5 au lieu de
  Symphoniste des senteurs R1, +29 871 ± 178 DPS (capture du 2026-12-01). Probablement le
  déchaînement qui ne se lance plus faute d'énergie : à confirmer par les attentes mesurées,
  puis l'afficher.
  Fait : volet « Pourquoi ? » sous chaque conseil (armes, artefacts, sets, progression) :
  DPS par personnage, attentes et stats finales du membre, avant / après, des mêmes combats.
  Escoffier confirmé : 25,8 s d'attente d'énergie par combat → 1 s, Recharge 131 % → 162 %,
  Skirk 56 496 → 79 334 DPS.
- [x] **8.12 Source sur chaque chiffre** (S)
  Petite étiquette cliquable : « gcsim v2.50.0 · 1 000 combats · rotation de <auteur> ».
  Lien vers la rotation sur la base KQM.
  Fait : étiquette « Source : gcsim v… · N combats · rotation publiée sur la KQM Sim Database »
  en tête du détail d'équipe (valable pour tous les onglets) et bouton vers
  `db.kqm.gg/db/<id>`. Pas d'auteur : le champ `submitter` de la base est un identifiant
  Discord (ou « migrated »), et la page KQM n'affiche aucun nom.
- [x] **8.13 Ouvrir dans le visualiseur gcsim** (M, voir 4.3)
  Voir la simulation complète (chronologie, chaque coup) dans l'outil officiel de gcsim,
  pour vérifier soi-même.
  Fait : gcsim lancé avec `-s` (1 000 combats, tes builds) ; il ouvre gcsim.app/local qui lit
  le résultat sur le PC (port 8381), puis s'arrête (au plus tard après 10 min). Explication et
  confirmation avant chaque lancement. Non vérifié dans l'appli installée.
- [x] **8.14 Armes non montées dites clairement** (S)
  « Épée de Favonius R2 · niv. 1 » surprend : afficher « niv. 1, comme dans ton inventaire »
  et, à part et étiquetée comme telle, la mesure de la même arme montée niveau 90
  (simulation gcsim d'une montée, comme la progression).
  Fait : « niv. 1, comme dans ton inventaire » ; chaque arme sous le niveau 90 est aussi
  mesurée montée au 90 (ascension 6), affichée à part et jamais utilisée pour classer ou
  conseiller. Xingqiu : Épée de Favonius niv. 1 93 447, montée au 90 97 180 DPS d'équipe.
