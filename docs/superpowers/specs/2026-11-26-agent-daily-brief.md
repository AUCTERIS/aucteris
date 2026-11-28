# Brief — Quotidien agent Octelis (2026-11-26)

Suite du plan `2026-11-25-aucteris-owned-runtime.md` (Tasks 1-9 closes).
Ce document est un **audit + plan d'exécution** : aucun code n'est modifié.

## État vérifié

| # | Sujet | État | Base existante |
|---|---|---|---|
| 1 | File FIFO par bot | ❌ absent | un seul `run_chat`, steering même chat, refus des autres |
| 2 | Pièces jointes réelles | 🟡 partiel | picker + `Part::Attachment` persisté + chemins dans le prompt ; champ `attachments` jamais rempli |
| 3 | Compaction de contexte | 🟡 partiel | `Harness::context_usage()` + events `ContextCompaction` ; desktop ne lit que `context_limit` |
| 4 | Mémoires d'agent | 🟡 partiel | MCP mémoire injecté côté missions (`mission.rs`) ; chats `use_mcp: false` |
| 5 | Harnais ACP supplémentaires | 🟡 partiel | `AcpHarness::{copilot, hermes, cline}` + `CursorHarness` ; kimi/mistral absents du runtime vendu |
| 6 | Endpoints OpenAI-compatibles | ❌ absent | catalogue statique, aucune config endpoint |
| 7 | Catalogue de modèles | 🟡 partiel | `SUPPORTED_MODELS` statique + `live_models` rempli par le runtime |
| 8 | Thèmes externes | ❌ absent | palettes compilées dans `theme.rs`, aucun JSON ni watcher |
| 9 | Steering UX | 🟡 partiel | `steer` fonctionne, aucun marqueur visuel du tour injecté |
| 10 | Branching | ❌ absent | chats/messages plats, aucune notion de fork |

## 1. File FIFO par bot — 2 à 3 jours

**Constat.** `Shell::submit` ne gère qu'un run : même chat → `engine.steer`,
autre chat → message système « Another chat is still running ». Aucune file,
aucune pause/reprise/annulation, rien de persistant.

**Étapes.**
1. Type `QueuedRun { id, chat_id, bot_id, prompt, attachments, state,
   created_at }` + `RunQueue` par bot (FIFO strict).
2. Actions : `PauseRun`, `ResumeRun`, `CancelRun`, `ReorderRun` ; un seul run
   actif par bot, badge sidebar + ligne « run actif : <chat> » dans le panneau.
3. Persistance dans `desktop-state.json` (même fichier atomique que le reste) ;
   au chargement, les runs `queued` survivent, un run `running` devient
   `interrupted` (jamais relancé automatiquement sans confirmation).
4. Refus explicite si le runtime ne sait pas s'arrêter proprement.

**Tests.** ordre FIFO, pause/reprise, annulation au milieu, round-trip JSON,
redémarrage avec run actif, deux chats en attente, affichage du propriétaire.

## 2. Pièces jointes réelles — 1 jour

**Constat.** Le picker existe (`pick_attachments`), les chemins sont affichés en
chips, persistés (`PersistedPart::Attachment`) et ajoutés au prompt texte. Mais
`Engine::start` construit la requête avec `attachments: Vec::new()`, alors que
`SessionRequest`/`RunRequest` exposent `attachments: Vec<String>` (chemins
absolus, inlining côté harness). Pas d'aperçu image.

**Étapes.**
1. Ajouter `attachments` à `BotRunConfig`, le remplir dans `submit`, le passer
   à `SessionRequest.attachments` après canonicalisation + déduplication.
2. Refuser un chemin disparu/non lisible avec un message clair (pas d'échec
   silencieux du run).
3. Aperçu : vignette pour images, carte nom/taille pour le reste ; retrait
   individuel avant envoi.
4. Supprimer tout contrôle d'attachement qui ne fait rien (vérifier le bouton
   du composer et l'ancien rendu).

**Tests.** requête contient les chemins, déduplication, fichier manquant,
persistance/rechargement du transcript, aperçu rendu pour image et fichier.

## 3. Compaction de contexte — 2 jours

**Constat.** `Harness::context_usage()` existe (ACP `mod.rs`, Claude `wire.rs`),
et les events `AgentEvent::ContextCompaction` sont normalisés. Le desktop ne
consomme que `context_limit` (jauge du panneau) ; aucune compaction déclenchée,
aucun indicateur dans le chat.

**Étapes.**
1. Sonder `context_usage()` en fin de tour et périodiquement pendant un long run.
2. Seuil (ex. 80 %) → déclencher la compaction supportée par le harness ; si
   aucun harness ne l'expose, afficher « compaction indisponible » et proposer
   un nouveau chat (ne pas simuler).
3. Afficher dans le chat : tokens utilisés / fenêtre, événement « contexte
   compacté » avec résumé, et état pendant l'opération.
4. Persister le dernier usage par chat pour l'indicateur au rechargement.

**Tests.** seuil, aucun dépassement silencieux, événement affiché, harness sans
compaction → message honnête.

## 4. Mémoires d'agent — 1 à 2 jours

**Constat.** Les missions injectent le plan MCP mémoire via le slot
`mcp_external`; les chats desktop envoient `use_mcp: false, mcp: None`.

**Étapes.**
1. Réutiliser la construction MCP de `mission.rs` pour tous les chats ;
   commande/args configurables, activation par bot.
2. Écran « Mémoires » : lister, rechercher, supprimer, désactiver par bot ;
   lecture seule si le serveur n'est pas disponible.
3. Ne jamais bloquer un run si le serveur mémoire échoue (dégradation visible).

**Tests.** requête chat contient le serveur, échec mémoire → run continue,
CRUD mémoire, isolation entre bots.

## 5. Harnais ACP supplémentaires — 2 jours

**Constat.** `AcpHarness` fournit déjà copilot, hermes, cline ; cursor passe par
`CursorHarness`. **kimi et mistral n'existent pas dans la révision vendue** :
il faudra soit les ajouter côté runtime (spec ACP + binaire), soit les marquer
non supportés — pas de faux catalogue.

**Étapes.**
1. Ajouter au catalogue desktop les harnais réellement construits + détection
   du binaire (`executable_on_path`) + modèles.
2. ProviderPicker : entrées groupées, icônes, état « non installé ».
3. Pour kimi/mistral : vérifier la spec ACP du binaire ; si absente, laisser
   hors catalogue avec un test qui le documente.

**Tests.** catalogue ↔ constructeurs, détection installé/absent, sélection
dans le formulaire.

## 6. Endpoints OpenAI-compatibles + détection locale — 3 à 4 jours

**Constat.** Aucun endpoint configurable ; `reqwest` est déjà une dépendance.

**Étapes.**
1. Modèle `Endpoint { id, label, base_url, api_key_ref, enabled }` + écran
   réglages (clé via secret local, jamais loggée).
2. Sonde `GET /v1/models` ; détection Ollama (`:11434`) et LM Studio (`:1234`)
   sur localhost uniquement, opt-in.
3. Brancher les endpoints comme runtimes (adaptateur OpenAI-compatible) ou
   like-and-document si le harness ne les supporte pas encore.
4. Tests avec serveur HTTP local mocké : succès, 401, timeout, URL invalide.

## 7. Catalogue de modèles — 2 jours

**Constat.** `SUPPORTED_MODELS` statique ; `live_models` reçoit les modèles
annoncés par le runtime mais rien n'affiche capacités/limites.

**Étapes.**
1. Métadonnées par modèle : fenêtre de contexte, outils, vision, raisonnement,
   limites connues, source (statique / live / endpoint).
2. Fusionner statique + live + `/v1/models` sans écraser une source par une autre.
3. UI : sélecteur avec capacités, avertissement si une capacité requise manque.

**Tests.** fusion, modèle inconnu, capacité absente, sérialisation.

## 8. Thèmes externes à chaud — 1 à 2 jours

**Constat.** Palettes compilées, aucun chargement JSON, pas de watcher.

**Étapes.**
1. Schéma JSON de palette + validation stricte (couleurs, contrastes).
2. Dossier `$XDG_CONFIG_HOME/octelis/themes/` (fallback legacy `aucteris`),
   watcher (notify ou polling gpui) sans redémarrage.
3. Erreur de thème → garder le thème précédent + message, jamais d'écran vide.

**Tests.** parse valide/invalide, ajout/suppression à chaud, fallback.

## 9. Steering UX — 0,5 jour

**Constat.** `engine.steer` + composer Send fonctionnent ; le message injecté
n'est pas distingué visuellement.

**Étapes.**
1. Marquer le message `steered` (transcript + persistance) et afficher un badge
   « Steering » / « injecté pendant le run ».
2. Message busy explicite quand le chat actif ne peut pas steers.

**Tests.** marqueur visible, persistance, pas de marqueur sur un envoi normal.

## 10. Branching de conversation — 2 jours

**Constat.** Aucun fork ; chats et messages sont plats.

**Étapes.**
1. `Chat { parent_chat_id, forked_from_message }` additif et sérialisé par
   défaut ; fork copie les messages jusqu'à l'index choisi.
2. Action « Fork from here » sur chaque message, parenté visible (breadcrumb).
3. Le fork ne partage pas le `session_id` du parent (nouveau run).

**Tests.** fork au début/milieu, parenté persistée, session non réutilisée,
suppression du parent sans casser le fork.

## Ordre recommandé

1. Pièces jointes (2) — petit, corrige un mensonge fonctionnel.
2. Steering UX (9) — petit, visible.
3. File FIFO (1) — socle du quotidien.
4. Mémoires (4) — valeur immédiate.
5. Compaction (3) — dépend du sondage runtime.
6. Branching (10).
7. Harnais ACP (5) puis catalogue modèles (7).
8. Thèmes externes (8).
9. Endpoints custom (6) — le plus gros et le plus risqué (sécurité réseau).

## Contraintes

- TDD, `cargo check -p` avant les builds lourds, jobs capés à 2.
- Toute migration de `desktop-state.json` doit rester lisible par l'ancienne
  version (champs `serde(default)`).
- Ne jamais afficher une capacité (mémoire, compaction, endpoint) que le
  runtime ne fournit pas réellement.
- Un run actif ne doit jamais être dupliqué : la file est la seule source de
  vérité pour l'ordre.
