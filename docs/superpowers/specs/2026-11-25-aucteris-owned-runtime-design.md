# Design — framework runtime intégré à Octelis

## Intention

Créer Octelis comme application indépendante construite à partir du framework déjà développé dans le projet voisin Komet. Octelis peut reprendre et adapter des composants du framework Komet au lieu de réinventer ses sessions, protocoles runtime, événements, contrôles et intégrations CLI. Une fois intégrés, ces éléments vivent dans le dépôt Octelis : aucune compilation ni exécution ne dépend du dépôt, du paquet Git ou de la publication de Komet. Les deux produits peuvent partager des dépendances tierces et une architecture similaire, mais évoluent indépendamment.

Le checkout ouvert se trouve actuellement dans `projet/aucteris`; le produit cible et la nouvelle identité demandés sont **Octelis**. Le plan inclut donc la transition des noms et métadonnées applicatifs vers Octelis, sans renommer le chemin local du checkout ni écraser les modifications préexistantes.

## Objectifs

- Retirer les dépendances Cargo `komet-harness` et `komet-proto` par Git.
- Porter dans le dépôt Octelis les composants du framework Komet utiles à Octelis, les renommer et les adapter aux frontières/domaines Octelis.
- Conserver les fonctions runtime réellement utilisées : intégrations CLI, streaming, sessions quand disponibles, interruption, approbations, questions, missions et modèles.
- Permettre à Octelis de partager les mêmes dépendances tierces et versions que Komet sans dépendre du projet Komet.
- Adapter le modèle de permissions par bot : espace privé, Read/Write distincts par dossier, approbation ponctuelle/persistante explicite, révocation et affichage des capacités réellement effectives.
- Garder chaque runtime honnête sur ses capacités ; un droit non appliqué par le sandbox ne doit jamais apparaître comme actif.
- Faire d’Octelis un produit identifiable par son nom, ses textes, ses métadonnées et sa documentation, et non une copie de l’interface Komet.

## Hors objectifs

- Maintenir un workspace Cargo qui englobe Komet et Octelis ou des dépendances de chemins pointant vers `../komet`.
- Publier le framework Octelis comme un paquet Komet ou appeler Komet à l’exécution.
- Copier l’application complète, la marque ou les écrans Komet quand Octelis a ses propres UX et besoins.
- Retirer les mentions de licence ou droits d’auteur de fichiers repris quand la licence l’exige.
- Affirmer un confinement de fichiers/processus non réellement appliqué.

## Provenance et licences

Le dépôt local `../komet` contient un `LICENSE` MIT qui indique explicitement que Komet est un fork de `zeronsh/comet` et que la licence amont est également MIT. Le portage doit donc commencer par une cartographie de provenance : code/framework original de Komet, code dérivé de Comet/amont, et dépendances tierces.

Le code peut être intégré dans Octelis sans dépendance logicielle sur Komet. Toutefois, les portions distribuées sous MIT gardent les obligations MIT applicables, notamment la conservation de l’avis de copyright et du texte de licence dans les copies ou portions substantielles. Ne pas prétendre que copier du code permet d’échapper à sa licence. Si l’objectif « éviter les licences » signifie qu’Octelis ne doit hériter d’aucune obligation de licence du code Komet/Comet, les parties concernées devront être réécrites proprement à partir des interfaces documentées, sans copier leur implémentation. Les dépendances tierces sélectionnées restent elles aussi soumises à leurs licences ; auditer et conserver leurs notices selon leurs conditions.

## Approches considérées

1. **Dépendance Git de Komet** : rapide, mais Komet reste dans le graphe de build et un changement de branche/tag/accès peut casser Octelis. Rejetée.
2. **Portage intégré du framework utile, puis adaptation indépendante** : reprendre dans le dépôt Octelis les crates/modules nécessaires, les intégrer comme sources locales sous des noms Octelis, conserver ou réécrire les portions selon provenance/licence, et partager les versions de crates tierces. C’est l’approche retenue : elle réutilise le travail existant tout en séparant réellement les deux projets.
3. **Réécriture complète depuis la documentation publique** : indépendance maximale de code source, mais recopie beaucoup de travail et de tests déjà réalisés. À utiliser seulement pour les modules dont la provenance ou les obligations ne conviennent pas, ou si l’objectif exige aucune réutilisation de code licencié.

## Architecture retenue

### 1. Audit et sélection du framework

Étudier `../komet` sans le modifier : workspace et dépendances, crates `proto`, `harness`, `engine`, drivers CLI, tests/fixtures, couches UI. Identifier les fonctions réellement consommées par Octelis et la chaîne de dépendances de chacune. Pour les fichiers repris, documenter leur provenance dans un inventaire interne au plan de portage (historique Git, auteur, relation à Comet, licence). Ne porter que le framework nécessaire, pas les applications Komet/sync/site.

### 2. Intégration sans dépendance

Importer les modules/crates sélectionnés dans le dépôt Octelis (probablement sous `crates/harness` et/ou de nouveaux modules locaux), renommer les packages, modules, symboles, erreurs et documentation propres à l’implémentation. Les chemins Cargo sont uniquement internes au workspace Octelis. Les changements faits ensuite dans Komet ne sont pas propagés automatiquement à Octelis.

La compatibilité protocolaire avec Claude, Codex, OpenCode, Devin, Grok, Gemini et les CLI reste une responsabilité d’Octelis par l’intermédiaire de ses drivers intégrés ; cela ne constitue pas une dépendance à Komet. Les versions de dépendances tierces peuvent rester identiques entre les deux projets sans créer de lien entre dépôts.

### 3. Contrat produit Octelis

Remplacer les imports directs Komet dans la UI/domaine par des API qui appartiennent à Octelis. Selon l’effort justifié, le portage peut garder le design général de session/harness de Komet tout en renommant et stabilisant ses interfaces. Les concepts sont réutilisés, l’identité produit et les politiques de permission appartiennent à Octelis.

### 4. Permissions et confinement

Les bots ont trois niveaux (`ReadOnly`, `WorkspaceWrite`, `DangerFullAccess` explicite), un espace privé assigné automatiquement et des grants dossier avec droits Read/Write indépendants. Les anciennes listes de dossiers sans droits explicites migrent en Read seul. Les approbations uniques expirent après l’action ; ajouter un droit persistant exige un choix distinct et des permissions explicites.

Les contrôles s’appliquent aux outils fichier et aux commandes/processus. Les grants ciblés ne sont actifs que pour un runtime dont les capacités et le mécanisme de sandbox garantissent réellement les chemins. Sinon ils restent configurés mais signalés inactifs. OpenCode demeure inactif pour le ciblage tant que ses mécanismes effectifs n’offrent pas ce contrôle. Une révocation affecte les runs futurs et arrête un run actif si le runtime ne garantit pas le retrait à chaud.

### 5. Identité Octelis

Mettre à jour les métadonnées de produit (nom/crate/bin/package/app id selon les contraintes de compatibilité), libellés UI, documentation courante, icônes/ressources et chemins de données sans perte des profils existants. Ne pas supprimer les mentions historiques utiles sur l’origine du portage ni les notices requises par les licences.

### 6. Retrait vérifiable de dépendance Komet

Aucun manifeste Octelis ou lockfile ne doit dépendre d’un paquet Komet ni d’un chemin Git Komet. Les traces d’origine dans un document de provenance ou l’historique peuvent subsister, mais aucune intégration fonctionnelle ne doit être requise au build ou à l’exécution. Vérifier également qu’aucun script appelle le binaire Komet ou ne lit son workspace.

## Surface de fichiers pressentie

- Source d’audit en lecture seule : `../komet/Cargo.toml`, `../komet/crates/{proto,harness,engine}/**`, drivers et tests utiles, `../komet/LICENSE`, historique Git.
- `Cargo.toml`, `Cargo.lock`, `crates/harness/Cargo.toml` et potentiellement nouveaux manifests locaux : portage, renommage et dépendances locales.
- `crates/harness/src/{lib,session,cli_backend,mission}.rs` et modules runtime : framework intégré, adapté et testé dans Octelis.
- `apps/desktop/src/{domain,application,infrastructure,presentation}/**` : contrats propres, permissions bot, persistance, orchestration et UI.
- `crates/core/src/**` : uniquement les adaptations nécessaires à l’exécution supervisée et à l’enforcement.
- `apps/desktop/Cargo.toml`, fichiers de métadonnées, ressources, documentation, `ARCHITECTURE.md`, ADR : identité Octelis et architecture sans dépendance externe Komet.
- Notices de licences : localiser les avis requis auprès des fichiers/crates portés et générer/mettre à jour les notices tierces selon les obligations applicables.

## Séquence de livraison proposée

1. Cartographier les crates/modules Komet utiles, dépendances tierces, provenance et contraintes de licence ; confirmer la sélection sans modifier Komet.
2. Porter les contrats et le cœur des sessions/runtime utiles dans le workspace local Octelis ; renommer et faire compiler le premier chemin de bout en bout.
3. Porter/adapter les intégrations runtime requises une à une en conservant leur comportement utile et en assurant des tests de parsing/fixtures/interruptions.
4. Migrer les missions, l’application desktop, les événements, approbations et capacités vers les sources intégrées locales.
5. Finaliser la permission par bot, confinement effectif et révocation ; toute capacité non prouvée reste inactive avec limite visible.
6. Adapter le centre des permissions, les cartes d’approbation et le reste de l’UI au vocabulaire et à l’identité Octelis.
7. Renommer les métadonnées produit/crates de manière compatible, migrer les données locales et mettre à jour l’architecture.
8. Retirer les dépendances Git Komet, régénérer le lockfile, vérifier l’indépendance de build/run et les notices de licence.

## Critères d’acceptation

- Le workspace Octelis compile/teste avec Komet absent du réseau et du checkout, et sans aucun chemin Git/chemin local vers Komet dans `Cargo.toml` ou `Cargo.lock`.
- Tous les comportements sélectionnés du framework sont fournis par les sources intégrées et adaptées dans le dépôt Octelis ; les modifications ultérieures de Komet n’affectent pas Octelis.
- Les runtimes possèdent des tests de protocole, streaming, erreur, interruption et capacités annoncées.
- Les permissions vérifient ReadOnly/WorkspaceWrite/DangerFullAccess, droits par dossier, approbations ponctuelles/persistantes, révocation, symlinks/chemins invalides et tentatives shell.
- L’UI sépare configuration et effectivité, nomme action et chemin ciblés, masque/désactive ce qui n’est pas appliqué et explique pourquoi.
- Les profils et conversations Aucteris actuels migrent sans perte ni élargissement de droits pendant le changement de nom vers Octelis.
- Les notices MIT héritées requises et les notices des dépendances tierces restent présentes ; le rapport de dépendances/licences ne prétend pas à une absence générale de licence.
- Aucune source de Komet n’a été modifiée durant le portage.

## Décisions prises pour le plan

- Projet cible : Octelis ; le checkout se nomme encore `aucteris`, donc le plan traite explicitement le renommage produit comme une tâche.
- Komet est une source de framework à porter, pas une dépendance Cargo.
- Le code repris est adapté dans le dépôt Octelis et découplé après portage.
- Les avis MIT ne sont pas supprimés. Si une portion ne peut pas être réutilisée selon la provenance/droits établis, elle est réécrite proprement.
- Komet est inspecté en lecture seule et ne reçoit aucune modification.
