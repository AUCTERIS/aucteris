# Configuration conversationnelle des bots — Design

## Intention

À la création, permettre à une personne de fournir uniquement le nom et le rôle de son bot. La spécialisation se poursuit dans son transcript, sous forme d’un dialogue guidé plutôt que d’un formulaire avancé. Exemple : « Nori », rôle « chercheur sur le bord genre ».

## Parcours souhaité

1. L’utilisateur crée le bot avec son nom et son rôle. Le runtime est celui déjà défini par défaut dans Aucteris ; les réglages d’identité visuelle sont générés/attribués comme aujourd’hui, sans ajouter de questions obligatoires.
2. Aucteris crée et sélectionne sa conversation. Le bot affiche une bienvenue avec deux actions claires : « Oui, continuer la configuration » et « Non, plus tard ».
3. Si la personne choisit « Non », aucune session de runtime n’est lancée. Aucteris enregistre des instructions de base sûres et adaptées au rôle. La configuration peut être reprise plus tard depuis l’aperçu du bot.
4. Si elle choisit « Oui », le runtime choisi pour ce bot mène un entretien dans le transcript. Il pose ses questions de façon conversationnelle en utilisant les mécanismes de questions existants. Les réponses enrichissent le profil de personnalité, style de réponse, méthode de travail et instructions.
5. À la fin, le runtime présente un résumé structuré de la configuration proposée. Aucteris valide et enregistre les champs du profil. Le profil modifié influence les prompts des sessions suivantes.

## Objectifs

- Ne demander que le nom et le rôle lors de la création.
- Garder l’accueil, les questions et les réponses dans le transcript du bot.
- Permettre au runtime choisi pour le bot de mener l’entretien.
- Confier à Aucteris la validation et la persistance des champs de profil.
- Conserver le caractère rétrocompatible des anciens bots et conversations.
- Permettre de quitter l’entretien sans laisser croire que la configuration est enregistrée.

## Hors périmètre

- Installer, attribuer ou autoriser des skills, connecteurs, outils ou dossiers.
- Modifier les configurations globales des runtimes, dont Claude Code.
- Faire dépendre le profil ou le parcours d’onboarding de Komet.
- Réécrire le panneau d’aperçu ou supprimer l’édition de profil existante.
- Garantir un entretien si le runtime du bot n’est pas installé : Aucteris doit signaler l’indisponibilité et garder le profil de base.

## Approches considérées

1. **Entretien mené par le runtime (retenu)** : l’agent choisi pose les questions via le protocole conversationnel du harness, puis émet une proposition de profil structurée que l’application valide et sauvegarde. C’est l’approche choisie par l’utilisateur. Elle donne la conversation la plus naturelle et garde la propriété du profil côté Aucteris, au prix d’une validation stricte du résultat final.
2. Questionnaire fixe géré par Aucteris : questions préécrites et réponses appliquées localement. Plus prévisible, mais l’agent ne conduit pas réellement le dialogue.
3. Formulaire avancé ouvert après création : simple à implémenter, mais ne correspond pas au parcours en transcript demandé.

## Architecture proposée

- **Formulaire de création** : le mode création collecte nom et rôle seulement. La création applique runtime par défaut, instructions de base, valeurs avancées vides et identité visuelle existante. Le mode modification peut conserver les contrôles avancés.
- **État du parcours** : ajouter un état d’onboarding explicite, sauvegardé dans Aucteris, pour distinguer l’accueil en attente, l’entretien en cours, l’entretien terminé, le choix « plus tard » et l’échec/indisponibilité. L’état doit empêcher un clic double de lancer deux sessions.
- **Choix d’accueil** : représenter les actions Oui/Non comme un choix local résoluble dans le transcript, séparé des questions protocolaires du runtime. Oui marque le choix résolu et démarre le run d’onboarding ; Non marque le choix résolu et conserve/applique le profil de base.
- **Prompt d’entretien** : construire un prompt de système applicatif distinct du prompt utilisateur ordinaire. Il demande un entretien adapté au nom et au rôle, une question à la fois, sans prétendre avoir des capacités non attribuées et sans appeler d’outils externes pour modifier les réglages. À la fin, le runtime doit produire un bloc JSON délimité avec les champs autorisés du profil (`personality`, `response_style`, `working_method`, `instructions`) et afficher un résumé lisible.
- **Validation côté Aucteris** : lire uniquement le message final du bot de ce run d’onboarding ; parser le bloc délimité avec un schéma fermé, limites de taille et champs de type chaîne. Si absent ou invalide, ne modifier aucun champ et laisser l’utilisateur corriger/reprendre plutôt que sauvegarder une interprétation libre. Ne jamais interpréter des instructions ordinaires, des réponses d’outils ou du texte du profil comme attribution de capacités.
- **Application** : après validation réussie, Aucteris copie ces champs dans le profil du bot et marque l’onboarding terminé. Les prochains prompts incluent les valeurs via `compose_prompt`. La configuration globale du runtime n’est jamais modifiée.
- **Persistance** : ajouter des valeurs par défaut pour l’état d’onboarding dans les fichiers de bots existants. Les nouvelles données de choix dans les messages doivent être sérialisables et tolérer l’absence de l’ancien format.
- **Échec runtime** : si l’exécutable est absent, le lancement échoue, ou le résultat de profil est invalide, garder les valeurs antérieures/de base, afficher une explication dans le transcript et conserver une action de reprise.

## Contraintes et décisions

- Nom et rôle sont les seuls champs nécessaires pour créer un bot.
- Le runtime de l’entretien est le runtime enregistré sur ce bot, choisi par le défaut de l’application à la création.
- « Non » n’exécute pas le runtime et applique un profil de base adapté au rôle.
- « Oui » délègue les questions au runtime, mais pas la mutation du modèle ou du stockage : Aucteris garde la validation et la sauvegarde.
- Le bloc final est limité au profil ; il ne peut pas écrire dans le catalogue de capacités ni dans les permissions.
- Le contenu du profil peut orienter le comportement, mais ne confère aucun outil, skill, connecteur ou droit d’accès.
- Toute reprise d’entretien devra être explicite et visible dans Aucteris ; les sessions ordinaires ne doivent pas être confondues avec une configuration.

## Questions d’implémentation laissées au plan

- Emplacement exact des types d’état et de choix locaux selon les conventions actuelles du domaine et de la sérialisation.
- Stratégie précise pour identifier le message final du run d’onboarding lorsque le runtime streame des segments et des questions.
- Libellés définitifs et action de reprise dans la carte d’accueil/aperçu.
- Tests de validation du bloc JSON, d’échec du runtime, de double-clic et de migration des anciennes sauvegardes.
