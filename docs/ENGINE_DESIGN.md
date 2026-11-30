> **Archivé le 2026-11-30.** La matrice de dégâts maison décrite ici a été abandonnée au profit de gcsim (voir `docs/PLAN.md`) et son code retiré du projet (il reste dans l'historique git, commit 9b0c2ba et antérieurs). Seules les couches « stats finales » et « formules de réactions » (encyclopédie) sont conservées.

# M.I.G.A. — Conception du moteur (Gate 0)

Statut : **validé le 2026-11-28, avec amendements** (Tauri + cœur Rust au lieu d'Electron + TypeScript, capture automatique réintégrée : voir `DECISIONS.md`). Les sections qui parlaient de TypeScript pour le moteur sont à lire « Rust ».
Date : 2026-11-28. Version du jeu de référence : 7.2 (sortie le 4 novembre 2026 ; date de la 7.3 **non annoncée officiellement**, le 16 décembre n'est qu'une estimation).

Ce document fixe le *comment* du moteur : langage, couches, modèle de données, source des données, niveaux de couverture et plan de validation. Il n'est pas une liste de formules vérifiées : chaque formule sera vérifiée, testée et étiquetée module par module (voir §8).

---

## 1. Objectifs et non-objectifs

**Objectifs**
- Calculer les stats finales et les dégâts de **tous** les personnages sortis à partir d'un export GOOD/Leyline.
- Simuler des équipes sur des rotations explicites, et produire DPS d'équipe, DPS personnel et dispersion.
- Servir de base à l'optimiseur d'artefacts, à la recherche d'équipes, au simulateur « et si » et aux priorités de farm.
- Rendre **l'ajout d'un personnage ou d'une arme rapide** : les chiffres sont générés, seule la logique propre au kit s'écrit à la main.
- **Ne jamais afficher un résultat sans ses hypothèses ni son niveau de fiabilité.**

**Non-objectifs (pour l'instant)**
- Reproduire les frames d'animation au frame près pour tous les personnages dès le départ.
- Modéliser les mécaniques d'IA ennemie (déplacements, invulnérabilités) au-delà d'hypothèses simples (cible unique, N cibles).
- Lire la mémoire ou les fichiers de données du jeu. Le moteur ne dépend que d'un état de compte normalisé, qu'il vienne d'un import GOOD, de l'éditeur manuel ou du module de capture (optionnel, processus séparé).

---

## 2. Architecture en couches

```
gamedata (JSON versionné, généré)          ← tools/ingest (développement seulement)
   │
L1  stats      : stats finales d'un personnage dans un contexte d'équipe
L2  hit        : dégâts d'un coup (toutes familles de réactions)
L3  kits       : personnages, armes, sets (données + logique déclarative)
L4  simulation : mode A « rotation analytique » / mode B « ligne de temps »
L5  optimizer  : artefacts, armes, équipes
L6  scenarios  : « et si », farm, comparaisons d'armes
```

Chaque couche ne dépend que des couches inférieures. L'UI (Electron) ne parle qu'aux couches L5/L6 via une API typée, exécutée dans des workers.

### L1 — Stats
- Un personnage dans un contexte = **vecteur de stats** dense (`Float64Array` indexé par une énumération de stats : PV, ATQ, DÉF de base et en %, maîtrise, recharge, taux et dégâts critiques, bonus élémentaires, bonus de soin, bonus par type d'attaque, réduction de RÉS, ignorance de DÉF, bonus de réaction, etc.).
- Stats de base = courbe de niveau × base + bonus d'ascension (données générées), plus l'arme (courbe + sous-stat), plus les artefacts (stat principale selon rareté et niveau, sous-stats), plus les bonus de set, plus les buffs actifs.
- Les buffs sont des **modificateurs** typés : `{source, cible, stat, valeur | fonction(stats), condition, durée, cumul}`. Les buffs qui dépendent d'une stat finale (ex. : bonus proportionnel aux PV) sont évalués dans un ordre défini (pré-buff puis post-buff) pour éviter les dépendances circulaires, comme le fait le jeu.

### L2 — Calcul d'un coup
Familles, chacune dans son propre module avec ses propres tests :

| Famille | Contenu | Statut des formules |
|---|---|---|
| Directe | multiplicateur × stat de scaling (+ dégâts plats) × (1 + bonus) × crit × DÉF × RÉS | classique, à re-vérifier sur le wiki |
| Amplifiante | vaporisation, fonte (×1,5 / ×2 × bonus de maîtrise) | classique, à re-vérifier |
| Additive | Aggravate, Spread (base de niveau × coefficient × bonus de maîtrise, ajoutés aux dégâts de base) | classique, à re-vérifier |
| Transformative | Surcharge, Supraconduction, Électrocharge, Dispersion, Éclosion, Bourgeonnement, Hyperéclosion, Brûlure, Fracture | classique, à re-vérifier |
| Lunaire | Lunar-Charged, Lunar-Bloom, Lunar-Crystallize | **À VÉRIFIER** : les sources communautaires se contredisent sur le bonus de maîtrise (5×EM/(EM+2100) contre 6×EM/(EM+2000)) et le calcul « par contributeur » |
| Stellar Glimmer | Stellar-Conduct, Stellar Swirl, Polestar Field | **À VÉRIFIER** : formule non trouvée en source primaire à ce jour |

Toute formule non vérifiée est implémentée derrière un drapeau `verified: false` : elle reste calculable, mais **tout résultat qui en dépend est marqué « mécanisme non vérifié » dans l'UI**.

### L3 — Kits
- **Données générées** (L0) : courbes, ascension, tableaux de multiplicateurs par niveau de talent, valeurs de raffinement des armes, valeurs des bonus de set.
- **Fichier de kit écrit à la main** (TypeScript, un fichier par personnage, arme ou set) : il *nomme* les entrées des tableaux générés et décrit :
  - les **actions** (attaque normale, chargée, plongeante, compétence, déchaînement) → liste de coups (multiplicateur référencé, stat de scaling, élément, tags d'attaque, groupe ICD, jauge élémentaire, particules d'énergie) ;
  - les **buffs** et **états** (passifs, constellations, effets d'arme et de set) sous forme de modificateurs de L1 ;
  - des **points d'accroche** de code seulement pour les mécaniques qui ne rentrent pas dans le modèle déclaratif (ex. : jauges propres à un personnage).
- Chaque élément d'un kit porte une **provenance** : `{source, version, verified}`.
- Les « versions améliorées » (ex. Witch's Revelation) sont des **variantes de kit** activables par personnage dans le profil.

Choix clé : les kits sont du TypeScript typé, pas un DSL maison. Raison : un DSL devient vite un langage de programmation incomplet ; le typage TS donne l'autocomplétion, les tests et la revue de code gratuitement, tout en gardant les chiffres hors du code.

### L4 — Simulation : deux modes
**Mode A — rotation analytique (priorité, livré en premier).**
Une rotation = liste ordonnée d'actions avec, pour chaque coup, le nombre de coups, la réaction attendue et les buffs actifs (fenêtres explicites). Résultat : espérance déterministe des dégâts et durée de rotation → DPS. Rapide (microsecondes par rotation), donc utilisable dans l'optimiseur et la recherche d'équipes. C'est le niveau de modélisation des feuilles de calcul communautaires de référence.

**Mode B — simulation sur ligne de temps (ensuite).**
Simulation à événements discrets (en frames) : temps de recharge, énergie et particules, ICD, jauges et auras, durée réelle des buffs, tirages critiques et aléa des particules en Monte-Carlo → moyenne **et dispersion**. Plus coûteux (millisecondes par itération), utilisé pour le classement final et la validation du mode A.

Le mode B ne remplace pas le mode A : les deux coexistent, et l'écart A/B est lui-même un indicateur de fiabilité de la rotation.

### L5 — Optimisation
- **Artefacts** : recherche exhaustive avec élagage (bornes supérieures par slot, filtres de set et de stat principale), parallélisée sur des workers. Voir le benchmark au §5.
- **Équipes** : génération sous contraintes (rôles, élément, énergie, survie), puis évaluation en mode A et raffinement des meilleures en mode B. Pour l'Abîme : choix de **deux équipes disjointes** maximisant un score combiné (problème d'appariement résolu exactement sur les N meilleures équipes candidates).

### L6 — Scénarios
Un scénario = un *delta* appliqué à un état de compte (constellation +1, arme X Rn, nouveau personnage avec un build hypothétique, autre set) suivi d'un nouveau calcul. Les tableaux « % DPS d'équipe / % DPS personnel » du cahier des charges sont un cas particulier (delta = arme).

---

## 3. Données de jeu : source et ingestion

### 3.1 Source principale retenue (à valider)
**Genshin Optimizer** (`frzyc/genshin-optimizer`), licence **MIT** `[VÉRIFIÉ: API GitHub, 2026-11-28]`, maintenu activement (dernier push le 2026-11-23).
- Son fichier généré `libs/gi/stats/src/allStat_gen.json` (~2,3 Mo) contient pour chaque personnage : élément, type d'arme, rareté, courbes de stats, bonus d'ascension, **tableaux de multiplicateurs de talents par niveau** ; plus les armes, les artefacts et les matériaux `[VÉRIFIÉ: inspection du fichier, 2026-11-28]`.
- **Ses clés sont exactement celles du format GOOD** (`Vesna`, `TravelerCryo`, `SkywardBlade`, …) : aucune table de correspondance à maintenir avec l'import.
- Couverture vérifiée : Vesna, Skirk, Columbina, Vodyanitsa, Linnea, Zibai, Alyosha, Aino, Illuga, Dahlia, Ifa, Varka, Sandrone, Odette, Escoffier sont présents ; **Danica et Anastasya absentes** (cohérent : pas encore sorties) ; Manekin et Manekina non trouvés sous ces clés (**à instruire**).
- Ses données proviennent elles-mêmes d'un datamine communautaire du jeu : ce sont, au fond, des **données de HoYoverse**. Le projet étant un projet de fan non affilié, on livre des chiffres de jeu (pratique courante des calculateurs), **sans image ni asset**. La licence MIT impose de conserver la notice de copyright de GO : elle ira dans `THIRD_PARTY_NOTICES.md`.

**Ce que GO ne donne pas sous forme de données** : la signification des index des tableaux de multiplicateurs, et la logique des passifs et constellations (elles sont dans son code). On écrit **nos propres kits** en s'aidant de ses fiches (MIT, donc consultables et adaptables avec attribution) et du wiki.

### 3.2 Autres références
| Projet | Licence | Usage autorisé |
|---|---|---|
| gcsim | **AGPL-3.0** `[VÉRIFIÉ: fichier LICENSE]` | Étude des mécaniques et **oracle de test lancé à part en développement**. **Aucune copie de code** (incompatible avec MIT). |
| genshin-db | MIT | Source secondaire possible (textes, noms localisés) |
| Wiki du jeu | contenu communautaire | Formules, données ennemies, vérification croisée |
| Irminsul | MIT | Hors périmètre (capture retirée) |

### 3.3 Outil d'ingestion (`tools/ingest`, développement seulement)
1. Télécharge la source à un **commit épinglé** (hash noté dans le manifeste).
2. Transforme vers le schéma M.I.G.A. (`gamedata/<version-jeu>/characters.json`, `weapons.json`, `artifacts.json`, `curves.json`, `i18n/{fr,en}.json`).
3. Ajoute la provenance à chaque entrée (`source`, `commit`, `ingestedAt`).
4. **Filtre les personnages et armes non sortis** à l'aide de `gamedata/released.json`, liste maintenue à la main avec la date de sortie et sa source. Règle « zéro fuite » : ce qui n'y figure pas n'est jamais livré.
5. Produit un **rapport de différences** avec la version précédente (nouveaux personnages, multiplicateurs modifiés). Chaque différence sur un personnage déjà validé invalide ses golden tests jusqu'à re-validation.

L'application livrée ne lit que `gamedata/`, embarqué dans l'exécutable. **Aucun appel réseau à l'exécution.** Les mises à jour de données passent par une nouvelle version de l'application ou, plus tard, par un paquet de données que l'utilisateur importe lui-même.

### 3.4 Langues (FR + EN)
Noms des personnages, armes et sets dans les deux langues depuis les données localisées générées (à confirmer : GO a une bibliothèque `dm-localization`). Interface traduite via des fichiers i18n propres au projet.

### 3.5 Ennemis
Niveau, RÉS de base par élément, réductions de DÉF et cas particuliers : table saisie à la main avec source (wiki), par ennemi utilisé dans les scénarios et l'Abîme. Profil par défaut : cible niveau 100, 10 % de RÉS partout (hypothèse affichée).

---

## 4. Niveaux de couverture (affichés dans l'UI)

| Niveau | Signification | Cible |
|---|---|---|
| **A — Stats** | Stats finales exactes, dégâts de chaque coup isolé, buffs simples | Tous les personnages sortis |
| **B — Rotation** | Rotation analytique (mode A) avec kit complet et golden tests passés | Personnages ajoutés un par un, en commençant par ceux des équipes de test |
| **C — Simulation** | Ligne de temps (mode B), énergie et dispersion, validée contre un oracle | Sous-ensemble prioritaire |

Un personnage sans niveau B n'apparaît **pas** dans un classement d'équipes chiffré : il est marqué « non simulable » avec la raison.

---

## 5. Langage et performance

**Décision finale (2026-11-28) : cœur en Rust (workspace cargo), application Tauri 2, interface TypeScript.** Le parallélisme passe par `rayon`. Les kits sont des modules Rust : données générées pour les chiffres, code typé pour la logique. Le texte ci-dessous est l'analyse d'origine qui justifiait TypeScript ; elle reste valable pour la performance (TS aurait suffi), mais la capture impose Rust et l'utilisateur a préféré un seul langage pour tout le cœur.

_Analyse d'origine :_

Benchmark `bench/optimizer-throughput.mjs` (2026-11-28, AMD Ryzen 5 7535HS, 12 threads, Node 24.16) : évaluation complète d'un build (somme de 5 artefacts, bonus de set, formule de dégâts) sur 7,8 × 10⁸ combinaisons synthétiques → **7,0 millions de builds par seconde et par cœur**, soit environ 70 à 80 millions par seconde sur la machine. Avec l'élagage habituel (filtres de stat principale et de set), un compte de 864 artefacts s'optimise en quelques secondes par personnage. C'est suffisant ; un gain de ×3 à ×5 en Rust ne justifie pas un second langage aujourd'hui (Rust n'est d'ailleurs pas installé sur la machine).

Recherche d'équipes : C(76, 4) ≈ 1,26 million d'équipes brutes. Elles ne sont pas toutes évaluées : on filtre par rôles et éléments, et on écarte les personnages sans build. Le mode A (microsecondes par rotation) suffit pour la passe large, le mode B ne sert qu'au raffinement des meilleures.

Pourquoi pas Tauri ou .NET : Node est déjà installé, une seule chaîne d'outils, et les kits en TS servent aussi bien au moteur qu'à l'UI. Electron alourdit l'exécutable (~100 Mo), ce qui est acceptable pour une application de bureau.

---

## 6. Rotations
- Format : fichier versionné par équipe (`rotations/<id>.json`) : membres, contraintes de build, séquence d'actions, réactions supposées, fenêtres de buff, **source** (guide, date) et version du jeu.
- Toujours affichée à côté du résultat. Modifiable par l'utilisateur dans l'UI (copie locale), avec un avertissement si elle diffère de la rotation sourcée.
- Pas de rotation sourcée → équipe « non simulable ». Une génération automatique de rotation est **hors périmètre** de cette phase.

---

## 7. Interface du moteur (esquisse)
```ts
computeStats(ctx: CharacterContext): StatVector
computeHit(hit: HitSpec, attacker: StatVector, target: EnemyState): HitResult  // avec trace des facteurs
runRotation(team: TeamSetup, rotation: Rotation, mode: 'A' | 'B', opts): RotationResult
// RotationResult = { teamDps, perCharacter, distribution?, assumptions[], unverified[] }
```
Chaque résultat porte une **trace** (facteurs de la formule) affichable dans l'UI : on peut toujours expliquer d'où vient un chiffre.

---

## 8. Validation (détail dans `VALIDATION.md`)
1. **Tests unitaires** par formule, à partir d'exemples chiffrés sourcés (wiki ou documents communautaires).
2. **Golden tests niveau A** : stats finales et dégâts d'un coup comparés à Genshin Optimizer (oracle de développement) sur des builds figés. Tolérance : 0,1 %.
3. **Golden tests niveau B/C** : rotations comparées à gcsim, **lancé séparément** en développement (pas de lien ni de copie de code). Tolérance initiale : 3 % sur le DPS d'équipe, écarts documentés.
4. **Plausibilité** : classements d'armes et de constellations confrontés aux tableaux publiés (Icy Veins, etc.), sans en faire une vérité.
5. Un personnage hors tolérance est marqué « non fiable » dans l'UI.

---

## 9. Risques principaux
| Risque | Mitigation |
|---|---|
| Mécaniques 7.x (Lunaire, Stellar) mal documentées | Drapeau « non vérifié » visible, tests à mettre à jour dès qu'une source primaire existe |
| Source de données unique (GO) qui cesse d'être maintenue | Schéma interne indépendant de GO ; l'ingestion peut être rebranchée sur une autre source |
| Volume de travail des kits (100+ personnages) | Niveaux de couverture ; priorité aux personnages des équipes testées ; kits courts grâce aux données générées |
| Rotations fausses | Rotations sourcées, affichées et éditables ; écart mode A / mode B surveillé |
| Questions de droits (noms et chiffres du jeu) | Aucun asset, mention « projet de fan non affilié », question à revoir avant diffusion |

---

## 10. Points à valider par l'utilisateur
1. GO (MIT) comme source principale des données générées, avec attribution.
2. TypeScript seul, avec Rust/WASM seulement sur besoin mesuré.
3. Mode A (rotation analytique) avant le mode B (ligne de temps).
4. Niveaux de couverture A/B/C affichés, et « non simulable » plutôt qu'un chiffre douteux.
5. Ordre des jalons : M1 (import + audit) → M2 (vœux) → M3 niveau A pour tous → M3 niveau B sur 3 équipes de test → M4.
