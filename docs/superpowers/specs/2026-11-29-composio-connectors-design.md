# Conception — Connecteurs Composio pour Octelis

## Intention

Permettre à une personne d’utiliser ses propres comptes Google, Slack, Notion, etc. depuis ses bots Octelis, sans compte ni backend Octelis. Le setup Composio est une configuration globale détenue par l’application Aucteris/Octelis : la personne configure sa clé Platform une seule fois dans Plugins/Paramètres, connecte les services depuis Plugins → Connecteurs, puis sélectionne les connecteurs autorisés pour chaque bot. Ce setup ne dépend d’aucun agent, CLI, runtime ou fichier de configuration spécifique à Claude, Codex ou un autre harness.

L’interface reprend la capture fournie : rubrique « Les plus utilisés », grille en deux colonnes, logo, nom, courte description, éditeur et action de connexion. Le catalogue et ses métadonnées viennent de Composio; Octelis ne prétend pas offrir une intégration qui n’existe pas dans le compte Composio.

## Objectifs

- Fournir un setup global à l’application pour saisir, valider, conserver et retirer la clé Composio Platform de l’utilisateur; le changement de bot ou de runtime ne doit ni le réinitialiser ni le déplacer dans la configuration de l’agent.
- Afficher un catalogue recherchable et les connexions existantes; commencer par les intégrations les plus utilisées renvoyées par Composio.
- Ouvrir le lien d’autorisation hébergé par Composio pour le service choisi et refléter les états en attente, connecté, erreur et déconnecté.
- Permettre d’assigner les connecteurs installés à un bot, et limiter chaque exécution à ces seuls connecteurs.
- Rendre leurs outils disponibles aux runtimes via un adaptateur MCP local inspiré de Komet.
- Garder les clés et secrets sur la machine et hors des fichiers de configuration, arguments de processus, logs, conversations et données UI sérialisées.

## Hors périmètre / anti-objectifs

- Aucun backend Octelis, compte utilisateur Octelis, clé Composio partagée par Octelis ou service cloud.
- Aucune implémentation OAuth spécifique aux fournisseurs : Composio héberge l’autorisation.
- Aucune clé Platform transmise aux bots/runtimes. Le catalogue UI ne reçoit jamais sa valeur.
- Aucun outil ou connecteur fictif, aucune liste de services codée comme si elle était garantie disponible.
- Pas d’exécution d’actions d’écriture sans les mécanismes d’approbation déjà fournis par le runtime; l’adaptateur ne doit pas contourner les permissions existantes.
- Pas de changement aux Skills ou à leur stockage.

## Approches considérées

1. **MCP Composio distant directement injecté dans chaque runtime.** Le plus petit chemin, mais la configuration MCP et ses identifiants arrivent aux processus agents; les runtimes Octelis ont des transports et garanties différents, et Claude compose aujourd’hui la config MCP en arguments de processus. Rejeté pour la clé Platform et pour garder une politique cohérente.
2. **Adaptateur local Octelis inspiré de Komet — retenu.** La clé Platform reste dans le coffre de credentials du système. Le moteur local utilise l’API/session Composio pour le catalogue, l’autorisation, l’état des comptes et les outils; un pont MCP local expose uniquement les outils du bot courant, sans clé Platform. C’est plus de travail mais correspond à l’architecture locale d’Octelis et à la sécurité demandée.
3. **Service backend Octelis.** Réduit la configuration pour l’utilisateur, mais nécessite identité, hébergement, stockage et exploitation. Écarté après clarification : setup par l’utilisateur, sans backend Octelis.

## Décisions et contraintes

### Setup et stockage

- La configuration est possédée par Aucteris/Octelis et stockée au niveau de l’application/appareil, indépendamment des bots et de leurs runtimes. Elle reste active lors du changement d’agent, de CLI, de bot ou de conversation; aucun fichier ou compte utilisateur propre à un agent n’est sa source de vérité.
- Une page de configuration Composio dans l’espace Connecteurs explique où obtenir une clé Platform et propose un champ masqué, « Tester et enregistrer », puis état « Configuré » et action de retrait/remplacement.
- Valider la clé par un appel réseau avant de remplacer la clé enregistrée; les erreurs restent génériques et sans secret.
- Stocker la clé dans le coffre de credentials du système via un port testable (keyring OS en production, backend mémoire dans les tests), comme Komet. Les préférences/persistance Octelis ne contiennent qu’un booléen d’état, jamais la clé.
- Créer ou réutiliser un identifiant local stable et opaque comme `user_id` Composio. Ne pas utiliser un identifiant constant partagé entre installations; ne pas lier ce choix à un compte Octelis inexistant.
- La connexion des fournisseurs ouvre le `redirect_url` Composio validé HTTPS et de domaine autorisé dans le navigateur système; Octelis recharge l’état de connexion au retour ou après actualisation.

### Catalogue et page Connecteurs

- Présenter « Les plus utilisés » en deux colonnes, avec logo, nom, description, « Connecteur · Par {éditeur} » et action « Connecter »/« Gérer » selon l’état.
- Alimenter les services et métadonnées par le catalogue Composio trié selon son usage, plutôt que coder Gmail/Slack/etc. comme des intégrations garanties.
- Ajouter recherche, état de chargement, état sans résultat, erreur réessayable et section/filtre des comptes connectés. Le nombre et le layout sont responsives; garder un état vide honnête lorsque la clé manque.
- L’action « Tout afficher » ouvre le catalogue complet; les logos externes sont traités comme des URL non fiables et ne doivent pas pouvoir déclencher navigation ou chargement de contenu arbitraire sans validation.
- Les détails de connexion affichent uniquement nom de service, statut et libellé non sensible renvoyés par Composio. L’utilisateur peut déconnecter un compte avec confirmation.

### Exécution des bots

- Le setup et les comptes connectés restent globaux à l’application; ajouter aux bots uniquement une liste d’IDs de connecteurs sélectionnés/permissions. Fichiers existants se chargent avec liste vide. Le formulaire ne propose que les connecteurs connectés.
- Au lancement d’un run, résoudre l’intersection entre les IDs assignés au bot, les connexions actives et les outils exposés par la session Composio. Une connexion absente/invalide ne donne aucun outil et produit un état explicite.
- Fournir un adaptateur/serveur MCP local limité au run/bot; son exécution appelle Composio avec les informations de session, pas avec la clé Platform exposée au runtime. Le mécanisme d’accès au pont local ne doit pas placer un jeton réutilisable dans les arguments de processus ou les logs; si un harness ne permet pas de transmettre ce transport local sans cette fuite, ne pas lui exposer les outils. Déclarer honnêtement les capacités par harness.
- Conserver les contrôles de permission runtime pour les opérations mutantes. Les outils d’écriture ne doivent pas être rendus silencieusement « lecture seule » ou automatiquement approuvés.
- Revoir l’exclusion Composio explicite dans l’injection Claude seulement une fois qu’un chemin MCP sûr et un test prouvent que les arguments/logs ne contiennent aucune clé sensible.

### Références et API

- Suivre les endpoints/schémas actuels Composio Platform Sessions, Connected Accounts/Connect Link et catalogue; ne pas recopier à l’identique les routes legacy Tool Router v3.1 de Komet.
- Composio Connect (`https://connect.composio.dev/mcp`) est le produit « For You » et n’est pas la clé Platform; ne pas mélanger les deux modèles.
- Documenter les limites connues : disponibilité du coffre selon OS, accès réseau Composio requis, statut d’un run si la clé est retirée pendant son exécution.

## Fichiers / zones probables

- `apps/desktop/src/presentation/ui/skills.rs` : remplacer l’état vide de Connecteurs par la vue catalogue; conserver la page Skills.
- `apps/desktop/src/presentation/ui/shell.rs`, `sidebar.rs`, `shell/actions.rs` : états de chargement, recherche, erreurs et actions UI Connecteurs.
- `apps/desktop/src/presentation/ui/dialog/settings.rs` ou sous-module Connecteurs : setup de clé et état configuré.
- `apps/desktop/src/domain/model.rs`, `infrastructure/storage.rs`, `dialog/bot_form.rs` : sélection de connecteurs par bot et compatibilité de persistance.
- `apps/desktop/src/application/engine.rs`, `shell/run.rs` : orchestrer clé/session, assignations et adaptateur local par run.
- `crates/runtime-proto/src/mcp.rs`, `crates/runtime/src/` : contrats sans secrets dans la vue publique et support MCP/runtime existant; ajouter un module Composio local si le découpage le justifie.
- `Cargo.toml`, manifests et lockfile : seulement les dépendances requises pour appels HTTP, ouverture URL ou coffre système après vérification de leur compatibilité.

## Vérification attendue

- Tests unitaires avec transports HTTP mockés : clé valide/invalide, pagination/catalogue, URL d’autorisation hostile refusée, connexion en attente puis réussie, comptes multiples et révocation.
- Tests stockage : clé absente des préférences, JSON des bots/chats, configuration/arguments propres aux agents, Debug, logs et réponses UI; elle est lue via un port coffre remplaçable. Tests de cycle de vie : config globale inchangée après changement de bot et de runtime.
- Tests d’exécution : bot non assigné, compte déconnecté, mauvais bot, clé retirée et runtime non compatible ne reçoivent aucun outil; bot assigné reçoit seulement les outils admissibles.
- Tests runtime : une requête MCP transite vers l’adaptateur local, les opérations mutantes gardent le consentement runtime et ni la clé Platform ni un jeton d’accès réutilisable au pont local n’apparaissent dans args, logs ou sortie de diagnostic.
- Vérification visuelle du catalogue en deux colonnes, de l’état setup requis, des états connecté/déconnecté/erreur et de la navigation Plugins → Connecteurs → Skills.
- `cargo fmt --all -- --check`, `cargo check -p aucteris-desktop`, tests concernés puis `cargo test -p aucteris-desktop --no-fail-fast`, et `git diff --check`.

## Décisions laissées à l’implémentation

- Choisir dans les API actuelles Composio la configuration de session qui permet à la fois l’autorisation côté UI et une exposition MCP/outil limitée; préserver la possibilité de reprendre les comptes sans réautorisation inutile.
- Réutiliser le coffre/port existant s’il existe côté runtime, sinon l’ajouter dans le plus petit crate propriétaire du secret sans le dupliquer entre UI, desktop et runtime.
- Sélectionner les runtimes capables du transport MCP local à partir de leurs capacités déclarées et documenter le repli pour les autres.
- Utiliser les icônes de marque conformes aux consignes Octelis (LobeHub catalog, SVG statiques embarqués côté GPUI avec licence) ou un pictogramme générique; ne pas inventer de noms d’actifs.
