# Frontière des capacités gérées par Aucteris

**Statut :** décision d’architecture pour la conception du système de personnalisation et de plugins  
**Portée :** bots, skills, connecteurs et préparation des sessions runtime

## Objectif

Aucteris doit pouvoir spécialiser ses bots sans faire de Komet la source de vérité de l’application ni modifier la configuration globale des runtimes installés par l’utilisateur. Les modules de Komet peuvent inspirer les contrats, les flux et les mécanismes ; toute intégration retenue doit être adaptée aux domaines et interfaces d’Aucteris.

Cette décision ne prétend pas que le harness actuel est déjà indépendant de Komet. `crates/harness` dépend aujourd’hui de `komet-harness` et `komet-proto` pour les sessions et les drivers. Elle définit la frontière à respecter pour le profil, les futures capacités et les plugins, et évite d’ajouter une dépendance supplémentaire du domaine plugin aux types ou à la configuration interne de Komet.

## Concepts distincts

- **Profil du bot** : nom, rôle, instructions, personnalité, style de réponse et méthode de travail. Il oriente le modèle et ne confère aucun accès.
- **Plugin** : capacité installable ou connectable, par exemple un skill ou un connecteur MCP/Composio.
- **Attribution** : décision persistée par Aucteris indiquant quels bots peuvent utiliser quels plugins.
- **Permission** : opérations ou outils qu’un bot est autorisé à utiliser pour un plugin.
- **Usage observé** : événement d’historique indiquant qu’une capacité a été utilisée. Il ne prouve ni attribution ni disponibilité actuelle.
- **Disponibilité effective** : capacité effectivement fournie à une session par un adaptateur compatible, après application des permissions.

Un rôle tel que « Chercheur » peut pousser le bot à demander un skill de recherche, mais seul le registre et le résolveur Aucteris peuvent confirmer qu’il est attribué et disponible.

## Responsabilités

### Aucteris

- possède les profils de bots, les identifiants de plugins, les attributions et les permissions ;
- possède le catalogue et le cycle de vie des plugins Aucteris ;
- résout, pour chaque session, la liste des capacités effectives du bot ;
- sélectionne un adaptateur de runtime et reçoit un résultat explicite pour chaque capacité : activée, indisponible ou refusée ;
- possède la préparation et le nettoyage des ressources temporaires de session ;
- garde les secrets hors des profils, prompts, historiques et journaux.

### Adaptateurs de runtime

- traduisent une demande de session Aucteris vers un mécanisme pris en charge par le runtime ;
- annoncent leurs capacités vérifiées, sans inférer qu’un runtime accepte une fonction donnée ;
- n’écrivent pas dans la configuration globale ou partagée du runtime ;
- retournent une erreur explicite si une capacité ne peut pas être injectée de façon isolée ;
- nettoient les ressources temporaires créées pour la session, y compris à l’interruption ou à l’échec.

### Harness

- exécute, interrompt et rapporte les événements de la session via son contrat d’exécution ;
- ne devient pas le propriétaire du catalogue de plugins, des profils, des attributions ou des secrets propres à Aucteris ;
- n’a pas à connaître Composio comme produit ni les règles métier de spécialisation d’Aucteris.

## Flux de session cible

```text
Profil du bot ───────────────┐
Attributions et permissions ├─> Résolveur Aucteris
Catalogue des plugins ──────┘          │
                                       v
                          Plan de capacités de session
                                       │
                                       v
                         Adaptateur runtime Aucteris
                           │                   │
                    configuration isolée   capacités effectives
                           │                   │
                           └────────> Harness ─┘
                                       │
                                       v
                         événements d’usage observé
```

Le plan de capacités est construit pour une session, pas ajouté durablement au profil global de Claude Code ou d’un autre runtime. Une capacité non supportée n’est pas injectée et reste signalée comme indisponible dans Aucteris.

## Isolation obligatoire

- Les skills gérés par Aucteris vivent dans un espace appartenant à Aucteris ; leur mécanisme de présentation au runtime est propre à l’adaptateur.
- Les connecteurs et leurs outils ne sont exposés qu’aux bots auxquels ils sont attribués et seulement selon les permissions accordées.
- Les secrets sont transmis au processus ou service qui en a besoin, au dernier moment possible ; ils ne sont jamais copiés dans le prompt ni dans l’historique.
- Les modifications de configuration partagée du runtime sont interdites, y compris en mode de commodité.
- Une préparation temporaire est détruite après la session. Si le runtime ne permet pas une configuration isolée ou un nettoyage démontrable, la capacité est déclarée indisponible.
- Une révocation est appliquée aux prochaines sessions. Pour une session active, Aucteris interrompt ou renouvelle la session si le retrait à chaud ne peut pas être garanti.

Le choix technique de la configuration isolée doit être vérifié runtime par runtime. Ce document n’affirme pas que Claude Code, Codex ou un runtime ACP particulier expose déjà une interface adaptée.

## Interface Aucteris visée

La future couche de capacités appartient au workspace Aucteris (cible proposée : `crates/capabilities`) et expose des contrats Aucteris neutres du runtime, par exemple :

- manifeste de plugin validé : identifiant, type, outils, version et capacités requises ;
- affectation par bot et permissions explicites ;
- plan de session résolu contenant uniquement les capacités effectives ;
- interface d’adaptateur pour préparer et terminer la session ;
- résultat d’activation par plugin, distinguant activé, refusé et indisponible.

Ces noms sont des concepts, pas encore une API figée. Le prochain plan d’implémentation devra confirmer les types et la frontière de stockage, éviter de déplacer prématurément le modèle de domaine, et couvrir les migrations de profils existants.

Aucune API de plugin ne doit réexporter un type `komet_*` ou exiger la présence du dépôt Komet pour lire/modifier les profils et attributions. L’adaptateur peut utiliser le driver actuellement fourni par Komet comme détail d’exécution, tant que les données et décisions plugin restent la propriété d’Aucteris.

## Hors périmètre immédiat

- intégrer Composio ou un autre connecteur externe ;
- découvrir, installer, supprimer ou attribuer effectivement des plugins ;
- écrire la configuration spécifique d’un runtime avant d’avoir prouvé son isolation ;
- retirer ou remplacer maintenant `komet-harness` et `komet-proto` ;
- prétendre qu’un usage observé correspond à un accès disponible.

## Critères d’acceptation de l’architecture

1. La création d’un bot reste possible avec nom, rôle et instructions ; les champs avancés demeurent facultatifs.
2. La vue d’ensemble permet de consulter et modifier tout le profil du bot.
3. Les profils et plugins sont des données possédées par Aucteris, indépendamment des types de Komet.
4. Un plan de session ne contient que les capacités attribuées et autorisées à ce bot.
5. Aucun connecteur ou skill Aucteris ne modifie les réglages globaux de Claude Code ou d’un autre runtime.
6. Une capacité non injectée ou non vérifiée est affichée indisponible, et non active.
7. Une indisponibilité de runtime ne bloque pas la lecture ou la modification des profils et attributions Aucteris.
