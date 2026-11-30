# Plugins — hub Skills et Connecteurs

## Intention
Regrouper les capacités extensibles de l’application sous une entrée **Plugins**, sans refaire la banque de skills existante. Les personnes peuvent accéder aux pages **Skills** et **Connecteurs** depuis ce hub.

## Objectifs
- Ajouter une entrée Plugins dans la navigation et deux pages accessibles : Skills et Connecteurs.
- Réutiliser la page Skills actuelle sans modifier ses opérations, ses données ni son intégration avec les bots.
- Fournir une page Connecteurs cohérente avec l’interface actuelle, explicitement vide tant qu’aucun connecteur n’est pris en charge.

## Hors périmètre / anti-objectifs
- Aucun connecteur fictif, catalogue, recommandation, installation, authentification ou logique d’intégration.
- Aucun changement au stockage, à la découverte, à l’import, à la suppression ou à l’usage des skills.
- Pas de nouveau système de plugins tiers : Plugins est une section de navigation interne, pas une API d’extensions.

## Approches considérées
1. **Entrée Plugins avec sous-navigation Skills / Connecteurs — retenue.** Centralise les deux pages sous une seule rubrique et conserve l’écran Skills existant; nécessite un état de navigation supplémentaire.
2. Entrées Skills et Connecteurs séparées — plus directes, mais ne correspond pas au regroupement demandé.
3. Onglets dans un écran unique — compact, mais mélange les pages et états; moins adapté à une page Skills déjà construite.

## Décision et contraintes
La navigation Plugins ouvre par défaut Skills. Ses sous-entrées gardent l’état sélectionné et permettent d’ouvrir Connecteurs. La page Connecteurs reprend les conventions visuelles et de navigation du desktop et indique sobrement qu’aucun connecteur n’est disponible pour le moment. Les labels sont **Plugins**, **Skills** et **Connecteurs**. La page Skills demeure intacte fonctionnellement.

## Vérification
Vérifier la navigation vers Skills et Connecteurs, l’état vide Connecteurs, le retour vers Skills sans perte de fonctionnement, ainsi que `cargo fmt`, `cargo check -p aucteris-desktop` et les tests desktop.
