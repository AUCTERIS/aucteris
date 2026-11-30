# Plugins Hub Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Regrouper les pages Skills et Connecteurs sous la navigation Plugins, en conservant Skills et en ajoutant un état vide Connecteurs.

**Architecture:** Étendre `Page` avec une route Connecteurs, créer un point d’entrée Plugins avec sous-navigation pour Skills / Connecteurs, et rendre une vue Connecteurs locale sans données ni intégration fictives. L’écran Skills existant est réutilisé sans changement fonctionnel.

**Tech Stack:** Rust 2024, GPUI, tests unitaires Rust du crate desktop.

**Spec:** `docs/superpowers/specs/2026-12-02-plugins-hub-design.md`

## Global Constraints

- Utiliser les libellés **Plugins**, **Skills** et **Connecteurs**.
- La navigation Plugins ouvre Skills par défaut.
- Skills conserve ses opérations et son intégration existantes.
- Connecteurs est explicitement vide; ne pas inventer catalogue, connecteur, installation ou intégration.
- Pas de dépendance ni de changement au stockage requis.

## Review Focus

- La page Connecteurs ne doit pas être traitée comme Chat ou déclencher l’édition de la recherche Skills.
- Revenir à Skills depuis Connecteurs conserve le comportement et les contrôles existants de Skills.
- L’état sélectionné de sous-navigation doit suivre la page affichée.
- L’état vide ne doit pas laisser croire que des connecteurs sont disponibles.

---

### Task 1: Navigation Plugins et page Connecteurs

**Files:**
- Modify: `apps/desktop/src/presentation/ui/shell.rs`
- Modify: `apps/desktop/src/presentation/ui/sidebar.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/keys.rs`
- Modify: `apps/desktop/src/presentation/ui/skills.rs` ou nouveau module local dédié si cela s’intègre mieux aux vues existantes

**Interfaces:**
- `Page` porte les états Chat, Skills et Connectors.
- Une sélection depuis la sous-navigation Plugins change la page et déclenche la découverte différée des skills uniquement lorsque Skills est ouverte.

- [x] **Step 1: Écrire les tests en échec** pour la distinction Skills/Connecteurs et les transitions page Plugins → Connecteurs → Skills, ainsi que la classification des pages Plugins distincte de Chat.
- [x] **Step 2: Lancer les tests ciblés** avec `cargo test -p aucteris-desktop <filtre>` et confirmer qu’ils échouent sur la navigation ou les variantes manquantes.
- [x] **Step 3: Implémenter les variantes de page et la navigation** : remplacer l’entrée Skills de la sidebar par Plugins, ajouter les sous-entrées Skills et Connecteurs, ouvrir Skills par défaut, et conserver le chargement différé exclusivement au choix de Skills.
- [x] **Step 4: Implémenter l’état vide Connecteurs** dans le vocabulaire visuel existant, avec une formulation explicite qu’aucun connecteur n’est disponible actuellement; conserver intégralement le rendu et les actions de `skills_page`.
- [x] **Step 5: Vérifier** avec `cargo fmt --all`, `cargo check -p aucteris-desktop`, `cargo test -p aucteris-desktop --no-fail-fast`, `cargo fmt --all -- --check` et `git diff --check`.
