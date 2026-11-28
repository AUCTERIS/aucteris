# Brief d'exécution — tâches 5 à 9

**Plan source :** `docs/superpowers/plans/2026-11-25-aucteris-owned-runtime.md`
**Base :** `68d2225` (Task 4 terminée, travail non commité)
**Worktree :** `octelis-runtime`
**Mise à jour :** 2026-11-26

Ce brief transforme les tâches 5 à 9 du plan en critères exécutables : état actuel
vérifié, fichiers, tests à écrire, critères d'acceptation et commandes. Il ne
remplace pas le plan ; en cas de divergence, le plan fait foi et ce brief est
corrigé.

## État de départ vérifié

- Task 4 terminée : `crates/runtime` (`aucteris-runtime`) et `crates/runtime-proto`
  (`aucteris-runtime-proto`) sont vendored, renommés, licenciés (MIT + `NOTICE`) ;
  plus aucune dépendance git Komet, `Cargo.lock` propre, checkout `/komet` intact.
- Contrat local : `crates/harness/src/backend.rs` (`Backend`, `BackendEvent`,
  `RunControls`) et `protocol.rs` (`SessionRequest`, `PermissionChoice`, etc.).
  `cli_backend.rs` et `mission.rs` n'utilisent plus le trait source ;
  `runtime_bridge.rs` adapte encore les drivers vendored.
- Permissions : `FolderGrant { path, read, write }` existe (`domain/model.rs:115`),
  la migration legacy existe (`infrastructure/storage.rs:334`, test `:957`).
  Mais `Engine::supports_scoped_folders` renvoie **false** en dur
  (`application/engine.rs:320`) : les grants ne sont jamais transmis aujourd'hui.
- UI d'approbation : les cartes appellent `Engine::answer_permission`
  (`presentation/ui/chat/cards.rs`), les libellés sont anglais (`Allow once`,
  `Deny`, `shell.rs:357`) et la carte de démonstration est dans `storage.rs:814`.
- Identité : titre de fenêtre `Aucteris`, `app_id` `aucteris-desktop`
  (`apps/desktop/src/main.rs:65-69`), binaire CLI `aucteris`, données
  `~/.local/share/aucteris` (`storage.rs:230`).
- Résidus Komet : 49 fichiers mentionnent `komet` (commentaires, docs, fixtures),
  76 lectures de variables `KOMET_*` dans le runtime vendored.

## Règles communes d'exécution

- TDD : écrire le test rouge, le voir échouer pour la bonne raison, puis coder.
- Un seul `cargo` à la fois (4 cœurs / 8 Go) ; `cargo check -p <crate>` d'abord,
  tests ensuite ; lancer les longues commandes en arrière-plan avec un log
  (`> /tmp/x.log 2>&1`) et ne jamais dépasser `jobs = 2`.
- Ne pas toucher `/home/jomvick/Bureau/Kc_Folder/projet/komet` ; vérifier
  `git -C ../komet status --porcelain` vide avant de conclure.
- Clore chaque tâche avec le script `task-done` (BASE `68d2225`), qui n'enregistre
  qu'en cas de succès des tests.
- Pas de nettoyage de style sur `crates/runtime` : il est vendored et reformaté une
  fois ; les diffs doivent rester minimaux.

---

## Task 5 — Modèle de permissions des bots, application et révocation

### Objectif

Une seule frontière d'autorisation Aucteris pour le quadruplet
*(bot, run, cible canonique, action)* : niveaux ReadOnly / WorkspaceWrite /
DangerFullAccess, grants lecture/écriture, refus par défaut, révocation qui arrête
le run quand elle ne peut pas être appliquée à chaud.

### Existant

- `FolderGrant::permits(path, write)` canonicalise le grant et la cible, exige
  `target.starts_with(root)`, puis teste `read` ou `write`.
- `storage.rs` migre `allowed_folders` en grants lecture seule quand
  `folder_grants` est vide (test existant `legacy_folder_grants_migrate_to_read_only`).
- `engine.rs` construit `SessionRequest` avec `allowed_folders` (tous les grants)
  et `sandbox_options` ; `auto_approve` seulement en DangerFullAccess.
- `CliBackend` ajoute tous les `allowed_folders` en montages **rw** : un grant
  lecture seule deviendrait écrivable si la liste était transmise. Aujourd'hui
  elle ne l'est pas (`supports_scoped_folders == false`), donc le risque est latent.

### Écarts à couvrir

1. `permits` refuse un fichier **inexistant** (canonicalisation de la cible) :
   impossible d'écrire un nouveau fichier dans un dossier autorisé. Canonicaliser
   le parent pour une cible absente, et refuser si le parent sort du grant.
2. Aucune fonction d'autorisation centrale : la décision est dispersée entre
   `engine.rs`, l'UI et les grants. Introduire une fonction pure
   `authorize(grants, target, action) -> Decision` dans `model.rs`, testée sans I/O
   lourde, utilisée par `engine.rs`.
3. Politique de chevauchement non définie : les droits sont **additifs**, un grant
   enfant en écriture ne réduit pas un grant parent en lecture seule, et un grant
   lecture seule ne confère jamais l'écriture.
4. `supports_scoped_folders` en dur à `false` : soit une vraie capability par
   runtime, soit un état explicite « grants inactifs » remonté à l'UI (Task 6).
   Ne jamais transmettre de grant comme effectif si le shell du runtime peut
   écrire hors périmètre.
5. Révocation : éditer/supprimer un grant pendant un run doit appeler
   `Sessions::stop` (interruption) et marquer la décision ; si le runtime sait
   révoquer à chaud, le prouver par test avant de s'y fier.

### Étapes

1. **Tests rouges** dans `domain/model.rs` :
   - ReadOnly / WorkspaceWrite / DangerFullAccess → décisions attendues ;
   - grant lecture seule vs écriture seule, sur fichier existant et nouveau ;
   - symlink interne pointant hors du grant → refus ;
   - chemin relatif, `..`, chemin invalide, grant inexistant → refus ;
   - chevauchement parent lecture seule + enfant écriture → enfant autorisé,
     parent non élargi ;
   - migration legacy : ancien dossier → lecture seule.
2. **Tests rouges** dans `domain/model.rs` / `application/engine.rs` :
   - `Autoriser une fois` ne persiste rien ;
   - grant explicite persistant après redémarrage (storage) ;
   - pas d'élargissement automatique (jamais `write` sans choix explicite) ;
   - édition/retrait d'un grant pendant un run → run arrêté, état propre ;
   - refus d'un run si le niveau demandé dépasse les capacités déclarées.
3. **Implémentation** : `Decision`/`authorize`, correction de `permits` (parent
   pour cible absente), câblage `engine.rs` (grants effectifs vs inactifs),
   séparation lecture/écriture si le contrat le permet, sinon déclarer la limite.
4. **Test de contournement shell** : pour chaque runtime du catalogue, vérifier
   si le shell peut écrire hors des chemins autorisés (bwrap/cgroup/sandbox
   fournisseur). Si oui, `supports_scoped_folders` reste `false` et les grants sont
   marqués inactifs, jamais passés comme effectifs.
5. **Vérifier les migrations** anciennes et nouvelles (fichier JSON existant,
   fichier absent, double migration) et la révocation à chaud.

### Critères d'acceptation

- Un tableau de décisions (niveau × grant × cible) est couvert par des tests purs.
- Aucun grant en lecture seule n'est transmis comme dossier inscriptible.
- Un run actif s'arrête si un grant est retiré et que la révocation immédiate
  n'est pas prouvée.
- `supports_scoped_folders == false` implique : grants inactifs visibles, aucun
  montage ajouté, aucun message trompeur.
- `cargo test -p aucteris-desktop -p aucteris-core` vert.

---

## Task 6 — UX d'approbation et Permission Center

### Objectif

Les cartes et le panneau bot consomment uniquement les types locaux
(`aucteris_harness::protocol`, `backend::Model`/capabilities) et disent la vérité
sur ce qui est demandé, accordé et réellement applicable.

### Existant

- `cards.rs` : carte d'approbation avec `choices`, `grant_folder_choice`, réponse
  via `Engine::answer_permission` ; le grant n'est appliqué que si la case est
  cochée et la décision non-Deny.
- `shell.rs:357` : `permission_label` traduit `Allow once` / `AllowAlways` / `Deny`.
- `storage.rs:814` : carte de démonstration anglaise (`Permission`, `Allow once`,
  `Deny`).
- Pas de gating par capacités : les choix persistants sont toujours proposés.

### Étapes

1. **Tests** (état/rendu, sans dépendre d'un serveur graphique si possible) :
   - la carte affiche l'opération exacte et le chemin complet de la cible ;
   - un refus ne modifie aucun grant ni niveau ;
   - `Autoriser une fois` ne persiste rien ;
   - `Ajouter ce dossier…` n'offre Lecture/Écriture que si applicable ;
   - les grants enregistrés sont listés séparément des demandes ponctuelles.
2. **Tests** : `supports_scoped_folders == false` → choix persistants désactivés
   avec explication ; run actif arrêté si le retrait ne peut être appliqué à chaud.
3. **Panneau bot** : niveau demandé vs effectif, workspace privé, grants
   Lecture/Écriture, exclusions, limitations du runtime, état « inactif ».
4. **Cartes** : `Autoriser une fois`, `Ajouter ce dossier avec les droits choisis`,
   `Refuser` ; désactiver/expliquer les choix persistants non supportés ;
   clavier/focus/disabled conformes au design GPUI existant.
5. **Vérifier** les états actifs, la révocation et la cohérence des libellés
   français dans toute l'UI.

### Critères d'acceptation

- Aucun libellé anglais résiduel dans les cartes d'approbation.
- Toute action persistante est soit appliquée, soit explicitement désactivée avec
  sa raison.
- Les tests de présentation/état passent sans réseau ni CLI installé.

---

## Task 7 — Identité Octelis et préservation des données

### Objectif

L'utilisateur voit Octelis ; les données Aucteris existantes restent lisibles et
migrent sans perte.

### Inventaire actuel

| Élément | Valeur actuelle | Cible |
|---|---|---|
| Titre fenêtre | `Aucteris` (`main.rs:65`) | `Octelis` |
| `app_id` | `aucteris-desktop` | `octelis-desktop` (si l'OS le permet) |
| Binaire CLI | `aucteris` (`apps/cli/Cargo.toml:9`) | `octelis` (alias possible) |
| Dossier données | `~/.local/share/aucteris` | `~/.local/share/octelis` + migration |
| Packages Rust | `aucteris-*` | **inchangés** (interne, risque inutile) |
| Docs/ADR | « Aucteris » | Octelis + note « superseded » |

### Étapes

1. **Inventaire** exhaustif : chemins XDG, config, titres, icônes, liens, `app_id`,
   noms de binaires ; séparer identifiants internes et visibles utilisateur.
2. **Tests** avec `XDG_DATA_HOME` temporaire :
   - premier lancement Octelis avec un état Aucteris existant → bots, chats,
     grants et réglages chargés ;
   - aucun fichier Aucteris supprimé ;
   - les deux dossiers présents → Octelis gagne, l'ancien reste intact ;
   - état corrompu → défauts, pas de crash.
3. **Renommage** des identifiants visibles seulement ; migration du dossier de
   données par renommage/copie sûre, jamais de suppression.
4. **Docs** : mettre à jour l'architecture et marquer les décisions Aucteris
   obsolètes ; conserver l'historique et les notices de licence.
5. **Vérifier** build + migration dans des XDG isolés, puis relancer l'app sur un
   profil migré.

### Critères d'acceptation

- `Octelis` partout où l'utilisateur voit le produit.
- Données Aucteris retrouvées après migration, sans perte ni doublon.
- Les noms de crates internes restent stables (sauf justification).

---

## Task 8 — Découplage Komet restant et audit des notices

### Déjà fait (Task 4)

- Dépendances git supprimées, remplacées par `crates/runtime` et
  `crates/runtime-proto` ; `Cargo.lock` sans entrée Komet.
- Licences MIT dans chaque crate vendored + `crates/runtime/NOTICE`.

### Reste

- 76 lectures de variables `KOMET_*` dans le runtime vendored
  (`KOMET_ACP_*`, `KOMET_CLINE_*`, `KOMET_OPENCODE_*`).
- Commentaires et docs mentionnant Komet (`engine.rs`, `theme.rs`, ADR, plan).
- Vérifier qu'aucun script de build/CI ne pointe vers `../komet`.

### Étapes

1. **Inventaire statique** : `grep -rn 'komet' --include='*.rs' --include='*.toml'
   --include='*.sh' .` hors `docs/` historique ; classer (compatibilité vs
   commentaire vs dépendance).
2. **Décision compatibilité** : accepter `OCTELIS_*` en priorité et garder
   `KOMET_*` en fallback documenté, ou renommer avec période de transition.
   Ajouter un test de précédence (`OCTELIS_*` gagne).
3. **Build isolé** : copier le dépôt (sans `../komet`) dans un répertoire temporaire
   et vérifier `cargo check --workspace` ; le checkout Komet ne doit pas être requis.
4. **Preuves** : `cargo tree --workspace` sans paquet Komet ; aucun manifeste avec
   `git = ...komet` ; aucun `use komet_harness` / `komet_proto`.
5. **Audit notices** : vérifier la couverture des portions copiées (runtime +
   proto), la présence des `LICENSE`, et mentionner la provenance dans le README
   ou `NOTICE` racine si nécessaire.

### Critères d'acceptation

- `cargo tree --workspace` ne contient aucun paquet Komet.
- Un build dans une copie isolée réussit sans le checkout Komet.
- Les variables legacy restent documentées ou ont un fallback testé.
- Notices MIT complètes et cohérentes.

---

## Task 9 — Vérification complète et revue indépendante

### Objectif

Prouver que le workspace est sain, que plus rien ne dépend fonctionnellement de
Komet et que les permissions/identités/migrations tiennent.

### Étapes

1. `cargo fmt --all --check`.
2. `cargo check --workspace --all-targets` (jobs = 2, jamais plus).
3. `cargo test --workspace` en séquentiel, logs séparés ; rapporter **tous** les
   échecs, y compris préexistants (comparer avec la base `68d2225`).
4. Matrice sécurité : canonicalisation, symlinks, contournement shell, approbations
   ponctuelles/persistantes, révocation, grants inactifs.
5. Preuves statiques : `cargo tree --workspace` sans Komet, grep des imports,
   `git -C ../komet status --porcelain` vide.
6. Revue finale : identité, migration des données, capacités réelles annoncées,
   notices de licence.

### Critères d'acceptation

- Toutes les commandes ci-dessus vertes ou échecs explicitement justifiés.
- Aucune régression introduite par le portage (comparer les tests par crate).
- Le ledger contient les Tasks 1 à 9 avec la commande de test utilisée.

---

## Ordre, dépendances et estimations

| Ordre | Task | Dépend de | Estimation |
|---|---|---|---|
| 1 | 5 — permissions | Task 4 | ~1 jour |
| 2 | 6 — UX approbation | Task 5 | ~0,5 jour |
| 3 | 7 — identité Octelis | Task 5 (migration) | ~0,5 jour |
| 4 | 8 — découplage Komet | Tasks 4-7 | ~0,5 jour |
| 5 | 9 — vérification | Tasks 5-8 | ~0,5 jour |

Task 6 peut démarrer en parallèle de Task 7 si les fichiers ne se chevauchent pas
(UI vs stockage/identité) ; Task 9 est strictement finale.

## Checklist de clôture (par tâche)

- [ ] Tests rouges écrits et vus échouer.
- [ ] Implémentation minimale, puis tests verts.
- [ ] `cargo fmt --all --check` et `cargo check -p` concernés.
- [ ] Plan : étapes cochées avec une note de preuve.
- [ ] `task-done` exécuté avec la commande de test réelle.
- [ ] Ledger relu : une ligne par tâche, pas de doublon.
## Résultat d'exécution (2026-11-26)

- **Task 6** : cartes et centre de permissions en français, cible d'écriture
  complète, `FolderOffer::Unsupported` explique l'absence de choix persistant,
  marqueur de dossier partagé avec la sauvegarde. 40 tests desktop.
- **Task 7** : titre/app_id/binaire CLI Octelis, migration copiée de
  `aucteris` vers `octelis` (ancien conservé, état existant prioritaire),
  ADR-0004, docs produit. Tests de migration dédiés.
- **Task 8** : plus aucune dépendance Komet, `into_runtime`, `KOMET_*`
  documenté comme compatibilité legacy, notices MIT en place.
- **Task 9** : `fmt` OK, `check --workspace --all-targets` OK, 553 tests
  workspace OK, 0 échec, 3 ignorés upstream ; `cargo tree` sans Komet ;
  checkout d'origine intact.

Limites assumées : aucun modèle d'exclusion n'existe dans le produit, donc
le centre n'en affiche pas ; les droits de dossiers restent inactifs tant
qu'un confinement shell n'est pas prouvé pour un runtime.
