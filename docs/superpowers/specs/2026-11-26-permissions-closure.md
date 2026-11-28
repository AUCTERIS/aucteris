# Clôture — priorités produit « accès compréhensibles, prévisibles, révocables »

Date : 2026-11-26 · Référence : commit `8b9e042`

Statut : **plan d'ingénierie (Tasks 1-9) clos**. Les points ci-dessous sont
vérifiés contre le code ; ✅ acquis, 🟡 partiel, ❌ non couvert.

## 1. Espace privé et droits par bot — ✅

- Le formulaire de création ne demande plus de dossier : `BotForm` n'a pas de
  champ dossier (`apps/desktop/src/presentation/ui/dialog.rs`).
- Chaque bot reçoit `AppStorage::bot_workspace_path(data_dir, id)` à la création
  (`shell/actions.rs`) et le moteur crée le dossier en `0700`
  (`application/engine.rs`, `is_private_workspace`).
- Défaut `WorkspaceWrite` ; `ReadOnly` est transmis au runtime ;
  `DangerFullAccess` n'est atteignable que par un choix explicite dans le
  centre de permissions.

## 2. Droits distincts par dossier — ✅

- `FolderGrant { path, read, write }` avec matrice testée
  (`grant_matrix_distinguishes_read_only_write_only_and_full_access`).
- L'ajout d'un dossier crée un droit **lecture seule**
  (`UiAction::AddAllowedFolder` → `FolderGrant::read_only`) : une demande
  d'écriture ne transforme jamais le dossier en accès complet.
- L'utilisateur ajuste ensuite Lecture/Écriture séparément dans le panneau.

## 3. Centre des permissions — 🟡

Présent : niveau sélectionné et ses limites, espace privé, dossiers ajoutés,
droits Lecture/Écriture, état « droits inactifs » du runtime, ajout /
modification / retrait.

Manquant :
- aucune notion d'**exclusions** dans le modèle, donc rien à afficher ;
- pas de valeur « niveau effectif » distincte du niveau demandé : seule
  l'avertissement d'inactivation des dossiers porte l'écart.

## 4. Approbations de fichiers explicites — ✅

- Carte : action + chemin complet (`Cible d'écriture : …`), commande exacte.
- Boutons : `Autoriser une fois`, `Ajouter ce dossier avec les droits choisis`
  (seulement si le runtime peut l'appliquer), `Refuser`.
- Une autorisation ponctuelle ne persiste pas (`one_shot_allows_never_persist_a_folder_grant`) ;
  les droits persistants vivent dans le centre, séparément.

## 5. Matrice de capacités des runtimes — 🟡

- `supports_scoped_folders` renvoie `false` pour tous les runtimes : OpenCode
  est bien bloqué pour l'accès ciblé, comme les autres.
- Aucune matrice par runtime (Claude / Codex / OpenCode / …) n'est exposée :
  le support Codex/Komet n'est pas suivi séparément.
- Les droits enregistrés restent visibles avec un avertissement explicite
  « inactifs » ; ils ne sont jamais présentés comme appliqués.

## 6. Confinement au niveau du runtime — ❌ (bloquant)

Le confinement des **processus/commandes** n'est pas prouvé : un shell peut
contourner les règles de dossiers. C'est la raison pour laquelle
`supports_scoped_folders` reste `false` et que `folder_grants_apply` ne passe
jamais de dossier aux runtimes. Le produit est honnête (rien n'est annoncé
comme confiné) mais la capacité elle-même n'est pas livrée.

## 7. Révocation — ✅

`AddAllowedFolder`, `RemoveAllowedFolder`, `SetFolderRights` et
`SetBotSandbox` appellent `stop_run_without_persist` avant mutation
(`presentation/ui/action.rs`) : le run actif s'arrête, le prochain run relit
les droits.

## 8. Persistance et migration — ✅

`folder_grants` est persisté par bot ; les anciens `allowed_folders` migrent
en lecture seule (`legacy_folder_grants_migrate_to_read_only`) ; les espaces
privés sont dérivés du data dir et survivent aux redémarrages.

## 9. Vérification des permissions — 🟡

Couvert : trois niveaux (`permission_levels_never_widen_access`), lecture/
écriture, chemins invalides, `..`, liens symboliques, approbations uniques et
persistantes, ajout/modification/retrait, révocation, différences entre
runtimes (tous refusent l'accès ciblé).

Non couvert : contournement par commandes (impossible à tester sans
confinement), et pas de test d'intégration UI du parcours complet
ajout → modification → retrait.

## Décision

Le plan d'ingénierie est clos et le comportement actuel ne ment jamais sur
les capacités. Pour cocher entièrement la priorité produit, il reste :

1. prouver le confinement shell/processus d'au moins un runtime, puis
   activer `supports_scoped_folders` pour lui seul ;
2. exposer une matrice de capacités par runtime (dont Codex/Komet) ;
3. ajouter un modèle d'exclusions et afficher le niveau effectif ;
4. ajouter le test de bout en bout ajout → droits → retrait → prochain run.
