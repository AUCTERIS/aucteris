# Composio Connectors Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ajouter à Aucteris/Octelis un setup Composio global à l’application, un catalogue de connecteurs et leur usage contrôlé par les bots, sans lier la configuration à un agent ou à son runtime.

**Architecture:** Aucteris/Octelis détient un seul setup Composio au niveau de l’application/appareil, persistant à travers bots, conversations et runtimes; le moteur local est seul à lire la clé dans le coffre système. Un client Composio utilise les APIs Platform Sessions, authorization/connected accounts et catalogue actuelles; un adaptateur MCP local limite chaque run aux connecteurs assignés au bot. La vue Connecteurs remplace l’état vide par un catalogue en deux colonnes inspiré de la capture et consomme uniquement les métadonnées disponibles au compte Composio.

**Tech Stack:** Rust 2024, GPUI, `reqwest`/`serde`, coffre de credentials du système, runtime MCP et tests existants.

**Spec:** `docs/superpowers/specs/2026-11-29-composio-connectors-design.md`

## Global Constraints

- Aucune clé Platform Composio partagée ni backend/compte Octelis; une configuration globale appartient à Aucteris/Octelis sur l’appareil de l’utilisateur.
- La clé et les connexions Composio ne sont jamais enregistrées dans une configuration propre à un agent, runtime, bot ou conversation; sélectionner un autre harness n’a aucun effet sur le setup global.
- La clé est stockée uniquement dans le coffre système; aucun fichier de préférences, log, Debug, argument de processus ou état UI ne doit la contenir.
- Utiliser les APIs Composio Platform actuelles : REST v3.1 (version courante à la date de rédaction) et le modèle Sessions, même lorsque les routes REST conservent le segment `tool_router`; vérifier chaque schéma officiel.
- Les URLs Connect Link ouvertes doivent être HTTPS et sur l’origine Composio attendue.
- Les bots n’obtiennent que les connecteurs sélectionnés et effectivement connectés; les runtimes non compatibles ne doivent pas feindre leur disponibilité.
- Les opérations mutantes restent sous le système d’approbation existant du runtime.
- Le catalogue « Les plus utilisés » vient de Composio; aucun faux connecteur ni liste de disponibilité garantie.
- Conserver la page Skills et le comportement d’import/usage des skills sans changement.

## Review Focus

- Clé invalide, coffre indisponible ou clé supprimée : test clé rejetée sans écraser la clé valide, aucune fuite et connecteurs désactivés.
- Réponse Composio malformée, pagination longue, erreur HTTP/rate-limit : test erreur récupérable, pas de blocage UI, pas d’état « connecté » inventé.
- URL de redirection hostile ou malformée : test refus avant ouverture du navigateur.
- Compte Connected/Initiated/Failed, comptes multiples pour un toolkit : test statuts fidèles et action de connexion/déconnexion correcte.
- Changement de bot/runtime, bot non assigné, compte révoqué, clé retirée, run interrompu ou runtime sans transport MCP sûr : test setup global conservé, aucun outil résiduel et aucun secret ni jeton d’accès réutilisable dans le processus.

---

## File map

- `crates/runtime/src/composio.rs` (nouveau) : client HTTP Composio, DTOs et validation d’URLs/identifiants.
- `crates/runtime/src/composio_credentials.rs` (nouveau) ou module d’infrastructure déjà présent : abstraction coffre système et état sans secret; à garder côté moteur, pas côté présentation.
- `crates/runtime/src/` : adaptateur MCP local, gestion de session/run et dispatch des outils vers Composio; toucher les adaptateurs existants uniquement au point d’injection MCP déjà employé.
- `crates/runtime-proto/src/` : contrats de catalogue/compte/état et appels UI-engine, avec DTOs publiques explicitement sans valeur de secret.
- `apps/desktop/src/application/engine.rs` : orchestration des appels Composio et résolution des connecteurs au lancement.
- `apps/desktop/src/domain/model.rs`, `infrastructure/storage.rs`, `presentation/ui/dialog/bot_form.rs` : permissions/assignments par bot migrables et défaut vide; le setup global n’est pas stocké dans `Bot` ni dans les données de conversation.
- `apps/desktop/src/presentation/ui/skills.rs` : page Connecteurs catalogue; `shell.rs`, `sidebar.rs`, `shell/actions.rs`, `shell/keys.rs` : états, chargement asynchrone, recherche et actions.
- `apps/desktop/src/presentation/ui/dialog/settings.rs` ou module de dialogue dédié : setup de clé et état « configuré » sans pouvoir la relire en UI.
- `Cargo.toml`, `Cargo.lock`, `apps/desktop/Cargo.toml`, `crates/runtime/Cargo.toml` : dépendances minimales, uniquement après vérification des APIs actuelles.

## Task 1: Contrats de données, secret store et client Composio Platform

**Files:**
- Create: `crates/runtime/src/composio.rs`
- Create: `crates/runtime/src/composio_credentials.rs` (ou emplacement d’infrastructure retenu après inspection)
- Modify: `crates/runtime/src/lib.rs`, `crates/runtime/Cargo.toml`, `Cargo.toml`, `Cargo.lock`
- Test: tests unitaires dans ces modules

**Interfaces:**
- Produces des types internes `ComposioApi`, `ComposioToolkit`, `ComposioAccount`, `ComposioConnectionLink`, `ComposioTool` et un trait de stockage credentials injectable.
- Les méthodes métier exposées au moteur doivent couvrir `validate_key`, `search_toolkits`, `connected_accounts`, `connect`, `disconnect`, création/reprise de session, lecture des outils et appel d’outil; aucune clé ne figure dans les types publics sérialisables.

- [ ] **Step 1: Tests en échec** pour validation de clé succès/401, mapping du catalogue (slug/nom/description/logo/éditeur), pagination/limites, comptes et statuts, refus d’URL hors HTTPS/origine autorisée, slug et account ID malformés.
- [ ] **Step 2: Confirmer RED** avec `cargo test -p aucteris-runtime composio --lib`; vérifier échec sur symboles/tests manquants.
- [x] **Step 3: Implémenter le client Platform** dans `crates/runtime/src/composio.rs`, sur les endpoints REST v3.1 et schémas actuels vérifiés de toolkit catalogue, Connected Accounts et Connect Link, sans copier les hypothèses ou le mapping legacy de Komet. Les méthodes Sessions/outils sont présentes mais restent non activées dans les agents.
- [ ] **Step 4: Tests HTTP déterministes** avec serveur mock local; aucun test unitaire ne dépend d’un compte Composio réel.
- [x] **Step 5: Implémenter le coffre** derrière un trait, avec keyring OS en production et backend mémoire en tests; `Debug` masque la clé, le test prouve qu’aucun fichier ne l’a reçue.
- [ ] **Step 6: Vérifier GREEN** avec `cargo test -p aucteris-runtime composio --lib` et `cargo fmt --all -- --check`.

## Task 2: Contrats UI-engine et setup de clé

**Files:**
- Modify: `crates/runtime-proto/src/entities.rs` ou créer `crates/runtime-proto/src/composio.rs`; `crates/runtime-proto/src/lib.rs`
- Modify: `apps/desktop/src/application/engine.rs`
- Modify: `apps/desktop/src/presentation/ui/dialog/settings.rs`, `dialog.rs`, `dialog/lifecycle.rs` ou sous-module dédié
- Test: protocoles et tests UI/settings existants

**Interfaces:**
- Ajouter des contrats sans secret : statut global configured, requêtes enregistrer/supprimer clé, catalogue, comptes, autorisation, déconnexion et erreurs typées/non sensibles. L’état Composio est propriété de l’application, jamais des DTOs bot/runtime.
- L’API de sauvegarde reçoit la clé en écriture seule; l’API de lecture ne renvoie que `configured: bool`.

- [ ] **Step 1: Tests en échec** : la réponse d’état ne contient jamais la valeur, clé vide/invalide refusée, validation distante avant remplacement, échec coffre ne signale pas succès, suppression retire le credential et le statut reste global après changement de bot/runtime.
- [ ] **Step 2: Confirmer RED** dans les tests du crate proto et les tests ciblés desktop/runtime.
- [ ] **Step 3: Ajouter les contrats sérialisés** avec `serde(default)` pour compatibilité des paramètres persistés et signatures précises pour chaque commande.
- [x] **Step 4: Relier l’application** au client et au credential store global; exécuter réseau/coffre hors du thread GPUI et ne jamais copier la clé dans les préférences, les modèles Bot/Chat, ni une configuration/variable propre à un agent ou runtime.
- [ ] **Step 5: Construire l’écran de setup** : champ masqué, lien vers l’espace Platform Composio, bouton « Tester et enregistrer », progression/erreur, état configuré et action retirer/remplacer. Ne jamais réafficher la valeur après enregistrement.
- [ ] **Step 6: Vérifier GREEN** avec tests ciblés, serialization assertions, `cargo check -p aucteris-desktop`.

## Task 3: Catalogue Connecteurs et parcours d’autorisation

**Files:**
- Modify: `apps/desktop/src/presentation/ui/skills.rs`, `shell.rs`, `shell/actions.rs`, `sidebar.rs`
- Modify: `apps/desktop/src/application/engine.rs`, contrats runtime-proto de Task 2
- Assets: `apps/desktop/assets/icons/` et `apps/desktop/src/presentation/assets.rs` seulement si les logos sont embarqués; respecter la licence et les IDs exacts du catalogue LobeHub
- Test: tests de filtrage/mapping UI et navigation existants

**Interfaces:**
- Le modèle UI consomme les DTOs publics de Task 2 et expose états loading/ready/error/empty, query et liste de comptes.
- Les callbacks UI demandent catalogue, connexion par toolkit et actualisation/déconnexion par ID; les handlers ne font pas de réseau bloquant.

- [ ] **Step 1: Tests en échec** pour tri « plus utilisés », recherche sans casse nom/description/éditeur, métadonnées absentes, zéro résultat, état sans clé, erreur réessayable et statut connected vs non-connected.
- [ ] **Step 2: Confirmer RED** par les tests ciblés desktop.
- [ ] **Step 3: Charger catalogue et comptes** via le moteur en tâche de fond; traduire les résultats API vers des modèles UI publics en filtrant toute donnée secrète.
- [x] **Step 4: Remplacer l’état vide Connecteurs** par la vue GPUI inspirée de la capture : titre « Les plus utilisés », action « Tout afficher », deux colonnes responsives, logo, nom, description, « Connecteur · Par {éditeur} », boutons Connecter/Gérer, recherche et section des comptes connectés.
- [ ] **Step 5: Ajouter setup requis, chargement, erreur, aucun résultat et catalogue complet** avec libellés français; garder Skills intact et la navigation Plugins existante.
- [x] **Step 6: Connecter un service** via un auth_config Composio géré et `/connected_accounts/link`, valider strictement l’origine, ouvrir le navigateur système et rafraîchir le compte via liste filtrée; aucun lien de callback ne contient de clé ni de jeton Octelis.
- [ ] **Step 7: Déconnexion** avec confirmation et rafraîchissement, en conservant le catalogue.
- [ ] **Step 8: Vérifier les tests UI ciblés,** la navigation et `cargo check -p aucteris-desktop`.

## Task 4: Assignation des connecteurs aux bots

**Files:**
- Modify: `apps/desktop/src/domain/model.rs`
- Modify: `apps/desktop/src/infrastructure/storage.rs`
- Modify: `apps/desktop/src/presentation/ui/dialog/bot_form.rs` et `dialog/lifecycle.rs`
- Test: tests modèle/storage/form existants

**Interfaces:**
- `Bot` reçoit une liste par défaut vide d’IDs toolkit connectés/sélectionnés; anciens JSON se décodent sans migration destructive.
- La validation d’assignation ne peut choisir que des intégrations configurées et connectées; la disponibilité runtime sera résolue plus tard au run.

- [ ] **Step 1: Tests en échec** pour ancien JSON sans champ, round-trip de plusieurs IDs, suppression d’une connexion qui rend une sélection inactive, formulaire qui n’offre pas les comptes non connectés.
- [ ] **Step 2: Confirmer RED** avec les tests ciblés desktop.
- [x] **Step 3: Ajouter la liste au modèle et stockage** avec `serde(default)` et sérialisation stable des IDs, sans stocker de clé/credential Composio.
- [ ] **Step 4: Ajouter les contrôles du formulaire bot** pour sélectionner/désélectionner les connecteurs disponibles; montrer clairement l’état non connecté et ne pas autoriser son choix.
- [ ] **Step 5: Vérifier GREEN** avec les tests storage/model/form ciblés.

## Task 5: Adaptateur MCP local et usage runtime

> **Garde-fou actif :** la configuration d’outils reste indisponible à tous les harnesses jusqu’à validation d’un transport local run-scoped qui applique allowlist et approbations sans URL/secret/token réutilisable dans argv ou logs. L’UI indique explicitement que les assignations enregistrées ne sont pas encore utilisables.

**Files:**
- Create: `crates/runtime/src/composio_mcp.rs` ou module dédié
- Modify: `crates/runtime/src/lib.rs`, `crates/runtime/src/claude/mod.rs`, `crates/runtime/src/claude/tests_mcp.rs`, `crates/runtime/src/acp/mod.rs`, `crates/runtime-proto/src/mcp.rs`, `apps/desktop/src/application/engine.rs`, `apps/desktop/src/presentation/ui/shell/run.rs`
- Test: tests MCP runtime et sessions desktop

**Interfaces:**
- Le moteur lit le setup global de l’application pour chaque run et fournit une résolution ne contenant que les toolkit/account IDs actifs autorisés par le bot; la clé Platform reste dans le client local Composio, jamais dans les paramètres du harness.
- L’adaptateur MCP local possède un catalogue d’outils issu de la session Composio et un dispatch vers `ComposioSession`; il n’expose ni la clé Platform ni des comptes étrangers au bot.
- L’authentification vers le pont local ne doit pas déposer un jeton réutilisable dans les arguments de processus ou les logs. Le transport réutilise la capacité MCP déjà déclarée par chaque harness; si cette contrainte ne peut être satisfaite, le connecteur est indisponible pour ce harness.

- [ ] **Step 1: Tests en échec** pour setup global conservé après alternance entre deux bots et deux runtimes, liste d’outils assignés uniquement, bot voisin isolé, compte/toolkit révoqué, session d’un run invalidée après arrêt, runtime non compatible et erreurs Composio propagées sans credential.
- [ ] **Step 2: Tests RED** dans `aucteris-runtime` et tests de démarrage de session du desktop.
- [ ] **Step 3: Implémenter session Composio** par utilisateur local stable et toolkit/account allowlist; utiliser REST v3.1 documenté pour configurer les outils au moteur Octelis. Ne jamais remettre `session.mcp.url`/`session.mcp.headers` au harness : les docs indiquent que le MCP hébergé peut transporter la clé projet `x-api-key`. Lire les schémas d’outils et les exécuter depuis Octelis selon la documentation REST actuelle. Le client interne dispose de méthodes de session non câblées aux agents; l’exposition runtime attend l’adaptateur local.
- [ ] **Step 4: Implémenter l’adaptateur MCP local** au niveau du moteur pour exposer les définitions et appels d’outils sélectionnés par le bot, avec arrêt garanti après interruption/fin. Avant de choisir le transport, inspecter les clients et contrats d’injection de chaque harness. Ne transmettre ni clé Platform, ni URL MCP hébergée Composio, ni token local réutilisable via argv/logs; n’activer que les harnesses dont un transport local sûr est vérifié. **Non livré dans cette itération : runtime_tools_available reste false.**
- [ ] **Step 5: Relier l’adaptateur aux requêtes runtime** via un canal qui n’exporte pas les identifiants Composio; retirer l’exclusion Composio Claude uniquement après qu’un test inspecte la configuration et les arguments produits et prouve qu’ils ne contiennent ni clé Platform, ni URL hébergée Composio avec accès, ni token local réutilisable.
- [ ] **Step 6: Déclarer incompatibilité** pour les harnesses ne permettant pas d’injecter un MCP local avec transport et authentification conformes aux contraintes; ne pas injecter une config invalide ni exposer credential ou jeton réutilisable à leur processus.
- [ ] **Step 7: Préserver approbations d’écriture** avec tests montrant qu’une opération mutante suit toujours le flux de permission existant et n’est jamais auto-approuvée par l’adaptateur.
- [ ] **Step 8: Vérifier GREEN** avec tests unitaires MCP/runtime et tests desktop ciblés.

## Task 6: Révocation, cycle de vie et limites d’erreur

**Files:**
- Modify: `crates/runtime/src/composio.rs`, `composio_credentials.rs`, `composio_mcp.rs`
- Modify: `apps/desktop/src/application/engine.rs`, `shell.rs`, `shell/actions.rs`
- Test: tests client/runtime/UI

- [ ] **Step 1: Tests en échec** pour retrait de clé pendant qu’aucun run n’est actif, fermeture d’un run local en cours, connect link abandonné/expiré, session Composio API expirée, erreur 429/5xx et plusieurs comptes pour un même toolkit.
- [ ] **Step 2: Confirmer RED** avec tests mocks déterministes.
- [ ] **Step 3: Implémenter révocation locale** : empêcher de nouveaux runs, invalider l’adaptateur local, retirer le credential et afficher l’état non configuré; un run déjà lancé termine/échoue proprement selon les limites du fournisseur sans laisser le pont ouvert.
- [ ] **Step 4: Ajouter erreurs/retry bornés** pour réseau, pagination et API; ne pas boucler sans limite et conserver le dernier état valide seulement lorsqu’il est explicitement daté et signalé comme stale.
- [ ] **Step 5: Vérifier GREEN** et tests de révocation.

## Task 7: Vérification d’intégration et sécurité

**Files:** tests existants de `crates/runtime`, `crates/runtime-proto`, `apps/desktop`; assets seulement si requis

- [ ] **Step 1: Ajouter tests de non-fuite** sur sérialisation DTO, Debug, logs capturés, mcp config Claude/ACP et stockage local; rechercher la chaîne marqueur de la clé Platform et du jeton local dans tout output capturé.
- [ ] **Step 2: Ajouter test de bout en bout simulé** : setup global configuré → changer de runtime/bot sans le perdre → liste de catalogue → lancement lien autorisé → état connecté mocké → assignment bot → session/run → tools/list puis tools/call d’un seul outil permis → run terminé et endpoint MCP fermé.
- [ ] **Step 3: Vérifier visuellement** les états setup manquant, connecté, erreur/aucun résultat, vue deux colonnes et Connecteurs → Skills; logos accessibles avec alternative textuelle.
- [ ] **Step 4: Exécuter** `cargo fmt --all -- --check`, `cargo check -p aucteris-desktop`, `cargo test -p aucteris-runtime --no-fail-fast`, `cargo test -p aucteris-runtime-proto --no-fail-fast`, `cargo test -p aucteris-desktop --no-fail-fast` et `git diff --check`.
- [ ] **Step 5: Essai utilisateur** avec une clé et un service Composio de lecture seule; consigner seulement le résultat fonctionnel et l’ID de log Composio, jamais de secret ni de données privées.

## Sources Composio à revalider pendant l’implémentation

- Sessions via MCP : `https://docs.composio.dev/docs/sessions-via-mcp`
- Configuration des sessions et toolkits/account allowlists : `https://docs.composio.dev/docs/configuring-sessions`
- Création/réutilisation de sessions : `https://docs.composio.dev/docs/sessions/create-and-reuse`
- Autorisation de toolkit et retour Connect Link : `https://docs.composio.dev/reference/sdk-reference/typescript/session`
- Connected Accounts et `link()` : `https://docs.composio.dev/reference/sdk-reference/typescript/connected-accounts`
- API keys et permissions : `https://docs.composio.dev/reference/authenticating-to-composio/project-api-key-permissions`

Vérifier version et formes de requêtes contre docs et réponses actuelles avant d’implémenter; les interfaces de Komet sont un modèle de responsabilités, pas une garantie que ses routes et champs sont encore actuels.
