# Réponse inline aux questions de configuration — design

## Intention
La personne répond à une question de configuration depuis la carte qui la pose, sans déplacer son attention vers le composeur du chat.

## Objectifs
- Le bouton « Reply » ouvre un champ de texte dans la carte, avec « Envoyer » et « Annuler ».
- Une réponse non vide reprend l’entretien de configuration via le flux d’envoi existant.
- Une carte ne passe à l’état répondu qu’après acceptation effective de l’envoi (y compris le steering accepté si un run est actif).
- Annuler ferme le champ sans répondre ni perdre le brouillon du composeur préexistant.
- Le clavier et le focus permettent d’écrire, envoyer et annuler.

## Hors périmètre
- Ne pas changer la politique d’outils/capacités ni le protocole structuré des questions.
- Ne pas ajouter un autre système de texte éditable si le composeur GPUI peut être réutilisé dans la carte.
- Ne pas modifier les cartes de questions du harness.

## Approches
1. **Champ inline dans la carte (choisie)** : intégrer le TextInput GPUI dans la carte, envoyer la réponse au flux setup existant. Avantage : répondre dans le contexte de la question; garde la réponse et les actions ensemble. Coût : gérer un champ focusable et son état dans la carte.
2. **Fenêtre séparée** : ouvrir une boîte de dialogue dédiée. Plus simple pour un long texte, mais éloigne la réponse de la question et ajoute une interruption modale.
3. **Composer du chat** : conserver le comportement actuel. Coût minimal, mais ne répond pas au besoin de répondre depuis la carte.

La solution 1 est retenue : la réponse à une question de setup est courte et contextuelle. Le composant TextInput existant gère la saisie native, tandis que le chat garde le chemin `submit` existant.

## Contraintes et comportement
- Respecter l’identité visuelle GPUI existante (thème, champs, bouton primaire/secondaire) et les règles d’accessibilité/focus.
- Réutiliser le chemin d’envoi existant (`setup_question_reply` / `submit_with_prompt`) plutôt que créer une voie runtime parallèle.
- L’ouverture de réponse ne modifie pas le brouillon ordinaire. « Annuler » restaure le contexte précédent.
- Refuser les réponses vides et les soumissions en double. Les réponses ne deviennent persistées dans la carte qu’après acceptation de l’envoi.
- Si un run est déjà actif, seules les réponses acceptées par le mécanisme de steering sont marquées comme envoyées.

## Reste au builder
Choisir le plus petit raccordement possible entre TextInput GPUI, l’état shell et les cartes; tester l’ouverture, l’annulation, la réponse vide et l’envoi accepté/refusé. Aucune migration de stockage n’est attendue.
