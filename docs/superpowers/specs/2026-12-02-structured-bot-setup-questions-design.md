# Structured bot-setup questions

## Intent
Make the bot setup interview easier to follow by showing each runtime-proposed question and the user's answer in a dedicated transcript card, similar to the existing setup-choice card.

## Goals
- Runtime proposes structured question data; Aucteris validates and renders it as a local card.
- Answers remain visible alongside their question in transcript history and survive save/load.
- Keep the existing interview, profile-review and explicit-approval flow.
- Continue to accept only the four approved profile fields through Aucteris validation; questions/answers do not grant capabilities or permissions.

## Non-goals / anti-goals
- Do not heuristically parse arbitrary prose into questions.
- Do not let the runtime write profile data directly or configure global runtime settings.
- Do not change ordinary runtime question cards outside bot setup.

## Approaches
1. Heuristically identify questions in streamed text — rejected as ambiguous and brittle.
2. Have the runtime emit a bounded structured question proposal, validate it in Aucteris, then render a local question card and associate the submitted answer — selected for predictable UI and clear ownership.
3. Replace the interview with a native form — rejected because the user chose to have the selected runtime conduct the conversation.

## Design / implementation calls
- Reuse the existing question-card visual language, but represent setup interview questions with a setup-specific local Part so they cannot accidentally answer or resume a runtime `UserInputQuestion` request.
- Validate the structured question block (bounded size, required string fields, no unknown keys); malformed proposals stay ordinary assistant text and never mutate profile data.
- The card's Reply action focuses the existing composer; submitting a non-empty reply associates the answer with that card, persists it, and sends it as the next interview turn. Keep the same selected runtime and setup status.
- Retain free-text reply as a supported answer path and preserve explicit profile approval before saving.
- New persisted fields must have serde defaults so older workspace files remain readable.

## Acceptance
- A structured interview question renders in a local card with a Reply affordance connected to the existing composer.
- Submitted answer appears on that same card, persists across reload, and is passed to the next interview turn.
- Malformed/oversized structured data does not create an interactive card or change the profile.
- Existing welcome choice, normal runtime question cards, profile review/approval, and legacy persistence continue to work.
