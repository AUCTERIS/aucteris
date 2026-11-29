# Inline Setup Question Reply Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a user answer an Aucteris setup question inside its card, with explicit Send and Cancel controls.

**Architecture:** Reuse the existing GPUI TextInput and setup reply submission path. Keep the in-card draft separate from the ordinary chat composer draft, and commit the answer to the card only after the current run/steering accepts it.

**Tech Stack:** Rust, GPUI, Aucteris desktop UI.

**Spec:** `docs/superpowers/specs/2026-11-29-inline-setup-question-reply-design.md`

## Global Constraints

- Preserve existing checkout changes and the established GPUI theme/component vocabulary.
- Profile fields do not grant tools, skills, connectors, or permissions.
- Setup question answers remain local Aucteris card state; do not route through harness `answer_question`.
- Empty answers and duplicate answers remain rejected.

## Review Focus

- Canceling an inline answer must not overwrite any existing composer draft.
- Empty submission and Enter behavior must not resolve the card or lose the draft.
- If the runtime rejects a start/steer, the card must remain unanswered and the response must remain recoverable.
- Switching chats while an inline field is open must not send to the wrong conversation.
- Focus should move to the inline field when Reply opens and return predictably after Send/Cancel.

---

### Task 1: Inline answer state and card controls

**Files:**
- Modify: `apps/desktop/src/presentation/ui/shell.rs`
- Modify: `apps/desktop/src/presentation/ui/chat/cards.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/actions.rs`
- Modify: `apps/desktop/src/presentation/ui/action.rs`
- Test: `apps/desktop/src/presentation/ui/shell/run.rs` (unit tests for answer acceptance/guard behavior, or adjacent focused test module)

**Interfaces:**
- Consumes: existing `Part::SetupQuestion`, `reply_to_setup_question`, `setup_question_reply`, and `submit_with_prompt` flow.
- Produces: an explicit inline reply state tied to `(chat_id, message_index, part_index)`, with independent answer text; card actions to open, edit, cancel, and submit that reply.

- [x] **Step 1: Write failing tests** for empty/duplicate answer rejection and state isolation from ordinary composer draft; test that cancellation leaves the setup question unanswered.
- [ ] **Step 2: Run the focused tests and confirm they fail** because no inline draft/cancel path exists.
- [x] **Step 3: Implement inline reply state and actions**. « Reply » opens the field; « Cancel » clears only inline state; the card renders a themed text field with « Envoyer » and « Annuler » and appropriate focus/keyboard affordances.
- [x] **Step 4: Run focused tests** and confirm they pass.
- [ ] **Step 5: Commit** the task only if the user explicitly requests commits; otherwise leave the existing checkout uncommitted.

### Task 2: Submit inline answers through the setup run

**Files:**
- Modify: `apps/desktop/src/presentation/ui/shell/run.rs`
- Modify: `apps/desktop/src/presentation/ui/shell/actions.rs`
- Test: `apps/desktop/src/presentation/ui/shell/run.rs`

**Interfaces:**
- Consumes: Task 1 inline reply state and card Send action.
- Produces: a submit routine that uses the current setup interview prompt path; card answer is persisted only after successful new-run start or accepted steering.

- [ ] **Step 1: Write failing tests** for non-empty inline send acceptance, empty send rejection, and runtime/steering rejection leaving the question unanswered and input recoverable.
- [ ] **Step 2: Run focused tests and confirm expected failures.**
- [x] **Step 3: Implement submission** by reusing the existing setup continuation prompt, preserving the ordinary composer draft, and clearing inline state only after acceptance. Ensure chat identity is checked before submission.
- [x] **Step 4: Run focused tests**, then `cargo test -p aucteris-desktop`.
- [x] **Step 5: Verify** with `cargo check -p aucteris-desktop`, `cargo fmt --all --check`, and `git diff --check`.

---

## Suivi

- Implémenté : champ de saisie peint dans la carte (même idiome que le composeur et la recherche du shell), focus dédié `setup_question_reply_focus`, touche Entrée = Envoyer, Échap = Annuler, coller via Ctrl/Cmd+V.
- `TextInput` (`presentation/ui/text_input.rs`) n'est instancié nulle part dans l'application : le composeur réel est un `div` focusable + `on_key_down`. La carte suit donc ce chemin plutôt que de réintroduire une entité inutilisée.
- Envoi : `Shell::submit_setup_question_reply` réutilise `setup_question_reply` + `submit_with_prompt` (prompt de continuation existant), met de côté puis restaure le brouillon et les pièces jointes du composeur, et ne vide l'état inline que si la carte est réellement passée à `answer: Some(_)`.
- Tests : `setup_question_reply_tests` couvre le brouillon (ouverture, annulation, refus du vide/mauvaise cible) ; `setup_question_answer_state_tests` couvre la porte d'acceptation extraite en `setup_question_awaits_answer` / `setup_question_has_answer` (question ouverte non renvoyable, question répondue verrouillée, mauvais index ou part non-question). Le raccordement GPUI lui-même (focus, `Window`, `submit`) n'est pas testable hors application : vérifié par compilation et revue du flux.
- Vérifications : `cargo test -p aucteris-desktop` (59), `cargo test -p aucteris-harness` (8), `cargo test -p aucteris-capabilities` (6), `cargo build -p aucteris-desktop --bin aucteris-desktop`, `cargo fmt --all --check`, `git diff --check` — toutes vertes. `impeccable detect` ne scanne que des surfaces web : il ne renvoie aucun résultat sur les fichiers Rust/GPUI de ce dépôt.
- `cargo clippy -p aucteris-desktop --all-targets` : seuls restent `FolderGrant::permits` (utilisé uniquement par un test ; le filtrage réel des dossiers autorisés est fait dans `harness::cli_backend`) et `workspace.package.publish` (inutilisé par cargo).
