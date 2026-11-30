//! Answering approval and question cards, rendering them in the transcript,
//! and closing them when a run ends.

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*, px};

use crate::domain::model::Part;
use crate::presentation::theme::{Theme, metrics, text as typo};
use crate::presentation::ui::shell::Shell;
use aucteris_harness::protocol::PermissionChoice;

impl Shell {
    /// Answer a permission card: the clicked button says what it means.
    pub(crate) fn answer_approval(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        choice_index: usize,
        cx: &mut Context<Self>,
    ) {
        let answered = self
            .workspace
            .chats
            .get_mut(chat_index)
            .and_then(|chat| chat.messages.get_mut(message_index))
            .and_then(|message| message.parts.get_mut(part_index))
            .and_then(|part| match part {
                Part::Approval {
                    request,
                    choices,
                    grant_folder_choice,
                    resolved,
                    ..
                } => {
                    let (label, choice) = choices.get(choice_index)?.clone();
                    let request = request.take()?;
                    *resolved = Some(label.clone());
                    Some((
                        request,
                        choice,
                        (*grant_folder_choice == Some(choice_index)),
                    ))
                }
                _ => None,
            });
        let Some((request, choice, grant_folder)) = answered else {
            return;
        };
        let accepted = self.engine.answer_permission(request, choice.clone());
        if accepted && grant_folder {
            let bot_id = self
                .workspace
                .chats
                .get(chat_index)
                .and_then(|chat| chat.bot.or_else(|| chat.members.first().copied()));
            let folder = self
                .workspace
                .chats
                .get(chat_index)
                .and_then(|chat| chat.messages.get(message_index))
                .and_then(|message| message.parts.get(part_index))
                .and_then(|part| match part {
                    Part::Approval { detail, .. } => detail
                        .lines()
                        .find_map(|line| {
                            line.strip_prefix(crate::domain::model::GRANT_FOLDER_MARKER)
                        })
                        .map(str::to_string),
                    _ => None,
                });
            if let (Some(bot_id), Some(folder)) = (bot_id, folder)
                && let Some(grant) = crate::domain::model::grant_from_choice(&choice, &folder)
                && let Some(bot) = self.workspace.bot_mut(bot_id)
                && !bot
                    .folder_grants
                    .iter()
                    .any(|existing| existing.path == grant.path)
            {
                bot.allowed_folders.push(folder);
                bot.folder_grants.push(grant);
            }
        }
        self.resume_after_answer();
        cx.notify();
    }

    /// Pick an option on a question card. Multi-select toggles instead.
    pub(crate) fn answer_question_choice(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        option_index: usize,
        cx: &mut Context<Self>,
    ) {
        self.free_text_question = None;
        let picked = self
            .workspace
            .chats
            .get_mut(chat_index)
            .and_then(|chat| chat.messages.get_mut(message_index))
            .and_then(|message| message.parts.get_mut(part_index))
            .and_then(|part| match part {
                Part::Question {
                    request,
                    index,
                    options,
                    multi_select,
                    selected,
                    ..
                } => {
                    let option = options.get(option_index)?.clone();
                    if *multi_select {
                        if let Some(position) = selected.iter().position(|s| *s == option) {
                            selected.remove(position);
                        } else {
                            selected.push(option);
                        }
                        return Some(None);
                    }
                    Some(Some((*request, *index, option)))
                }
                _ => None,
            });
        match picked {
            Some(None) => cx.notify(),
            Some(Some((request, index, label))) => {
                self.engine
                    .answer_question(request, index, vec![label.clone()], None);
                self.mark_question(request, index, label);
                cx.notify();
            }
            None => {}
        }
    }

    /// Send a multi-select answer: everything toggled on, in click order.
    pub(crate) fn answer_question_multi(
        &mut self,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        cx: &mut Context<Self>,
    ) {
        let picked = self
            .workspace
            .chats
            .get_mut(chat_index)
            .and_then(|chat| chat.messages.get_mut(message_index))
            .and_then(|message| message.parts.get_mut(part_index))
            .and_then(|part| match part {
                Part::Question {
                    request,
                    index,
                    selected,
                    ..
                } => Some((*request, *index, selected.clone())),
                _ => None,
            });
        let Some((request, index, labels)) = picked else {
            return;
        };
        let label = if labels.is_empty() {
            "Skipped".to_string()
        } else {
            labels.join(", ")
        };
        self.engine.answer_question(request, index, labels, None);
        self.mark_question(request, index, label);
        cx.notify();
    }

    /// Mark every card of that question as answered, wherever it lives.
    pub(crate) fn mark_question(&mut self, request: u64, index: usize, label: String) {
        for chat in &mut self.workspace.chats {
            for message in &mut chat.messages {
                for part in &mut message.parts {
                    if let Part::Question {
                        request: part_request,
                        index: part_index,
                        secret,
                        resolved,
                        ..
                    } = part
                        && *part_request == request
                        && *part_index == index
                    {
                        // A secret answer never lands in the transcript.
                        *resolved = Some(if *secret {
                            "Answered privately".to_string()
                        } else {
                            label.clone()
                        });
                    }
                }
            }
        }
        self.resume_after_answer();
    }

    /// The agent can run again once it has its answer.
    fn resume_after_answer(&mut self) {
        if let Some(bot) = self.run_bot.and_then(|id| self.workspace.bot_mut(id)) {
            bot.presence = crate::domain::model::Presence::Working;
            bot.activity = "Resumed".into();
        }
        if self.status.is_some() {
            self.status = Some("Resumed".into());
        }
        self.workspace.replace_last_preview();
    }

    /// A run that ended leaves no clickable card behind: the harness is gone,
    /// so an answer would go nowhere.
    pub(crate) fn close_cards(&mut self) {
        for chat in &mut self.workspace.chats {
            for message in &mut chat.messages {
                for part in &mut message.parts {
                    match part {
                        Part::Approval {
                            request, resolved, ..
                        } if resolved.is_none() => {
                            request.take();
                            *resolved = Some("Run ended".to_string());
                        }
                        Part::Question { resolved, .. } if resolved.is_none() => {
                            *resolved = Some("Run ended".to_string());
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Render an approval or question card attached to a streamed reply.
    pub(super) fn card_view(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
        chat_index: usize,
        message_index: usize,
        part_index: usize,
        part: &Part,
    ) -> AnyElement {
        match part {
            Part::SetupQuestion { question, answer } => {
                let answered = answer.is_some();
                let chat_id = self.workspace.chats.get(chat_index).map(|chat| chat.id);
                let replying = chat_id.is_some_and(|chat_id| {
                    self.setup_question_reply_draft.target()
                        == Some((chat_id, message_index, part_index))
                });
                let answer_text = answer.clone();
                let can_reply = !answered
                    && !self.running()
                    && self
                        .workspace
                        .chats
                        .get(chat_index)
                        .and_then(|chat| chat.bot)
                        .and_then(|id| self.workspace.bot(id))
                        .is_some_and(|bot| {
                            bot.setup_status
                                == crate::domain::model::BotSetupStatus::InterviewInProgress
                        });
                div()
                    .id(("setup-question-card", message_index * 32 + part_index))
                    .w(px(metrics::CARD_WIDTH))
                    .max_w(px(metrics::BUBBLE_MAX_WIDTH))
                    .p(px(metrics::CARD_INSET))
                    .rounded(px(metrics::RADIUS_BUBBLE))
                    .bg(theme.card)
                    .border_1()
                    .border_color(theme.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_2))
                    .child(div().text_size(px(typo::TINY)).text_color(theme.ink_tertiary).child("BOT SETUP · QUESTION"))
                    .child(div().text_size(px(typo::BODY)).text_color(theme.ink).child(question.clone()))
                    .when_some(answer_text, |this, answer| {
                        this.child(div().p(px(metrics::SPACE_2)).rounded(px(metrics::RADIUS_CONTROL)).bg(theme.inset).text_size(px(typo::META)).text_color(theme.ink_secondary).child(answer))
                    })
                    .when(can_reply && !replying, |this| {
                        this.child(
                            div()
                                .id(("setup-question-reply", message_index * 32 + part_index))
                                .role(gpui::Role::Button)
                                .aria_label("Reply to setup question")
                                .tab_index(0)
                                .h(px(metrics::MENU_ROW))
                                .px(px(metrics::SPACE_3))
                                .rounded_full()
                                .bg(theme.accent)
                                .text_color(theme.on_accent)
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .text_size(px(typo::META))
                                .on_click(cx.listener(move |this, _event, window, cx| {
                                    this.dispatch(
                                        crate::presentation::ui::action::UiAction::ReplyToSetupQuestion {
                                            chat: chat_index,
                                            message: message_index,
                                            part: part_index,
                                        },
                                        cx,
                                    );
                                    window.focus(&this.setup_question_reply_focus.clone(), cx);
                                }))
                                .child("Reply"),
                        )
                    })
                    .when(can_reply && replying, |this| {
                        let answer = self.setup_question_reply_draft.text().to_string();
                        let empty = answer.is_empty();
                        let send_enabled = !answer.trim().is_empty();
                        this.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(metrics::SPACE_2))
                                .child(
                                    div()
                                        .id(("setup-question-reply-input", message_index * 32 + part_index))
                                        .w_full()
                                        .min_h(px(metrics::CONTROL_LG))
                                        .px(px(metrics::SPACE_3))
                                        .py(px(metrics::SPACE_2))
                                        .rounded(px(metrics::RADIUS_CONTROL))
                                        .bg(theme.inset)
                                        .border_1()
                                        .border_color(theme.hairline)
                                        .track_focus(&self.setup_question_reply_focus)
                                        .tab_index(0)
                                        .cursor_text()
                                        .flex()
                                        .items_start()
                                        .overflow_hidden()
                                        .font_family(theme.font_sans.clone())
                                        .text_size(px(typo::BODY))
                                        .text_color(if empty { theme.ink_tertiary } else { theme.ink })
                                        .on_click(cx.listener(|this, _event, window, cx| {
                                            window.focus(&this.setup_question_reply_focus.clone(), cx);
                                            cx.notify();
                                        }))
                                        .on_key_down(cx.listener(Self::on_setup_question_reply_key))
                                        .child(div().min_w(px(metrics::ZERO)).child(if empty {
                                            "Type your answer…".to_string()
                                        } else {
                                            answer.clone()
                                        }))
                                        .when(self.caret_visible, |this| {
                                            this.child(
                                                div()
                                                    .w(px(metrics::PX_1))
                                                    .h(px(metrics::PX_18))
                                                    .flex_shrink_0()
                                                    .bg(theme.ink_secondary),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(metrics::SPACE_2))
                                        .child(
                                            div()
                                                .id(("setup-question-send", message_index * 32 + part_index))
                                                .role(gpui::Role::Button)
                                                .aria_label("Send setup answer")
                                                .tab_index(0)
                                                .h(px(metrics::MENU_ROW))
                                                .px(px(metrics::SPACE_3))
                                                .rounded_full()
                                                .bg(theme.accent)
                                                .text_color(theme.on_accent)
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .text_size(px(typo::META))
                                                .when(!send_enabled, |this| this.opacity(0.35))
                                                .on_click(cx.listener(move |this, _event, window, cx| {
                                                    this.submit_setup_question_reply(
                                                        chat_index,
                                                        message_index,
                                                        part_index,
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child("Envoyer"),
                                        )
                                        .child(
                                            div()
                                                .id(("setup-question-cancel", message_index * 32 + part_index))
                                                .role(gpui::Role::Button)
                                                .aria_label("Cancel setup answer")
                                                .tab_index(0)
                                                .h(px(metrics::MENU_ROW))
                                                .px(px(metrics::SPACE_3))
                                                .rounded_full()
                                                .bg(theme.inset)
                                                .text_color(theme.ink_secondary)
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .text_size(px(typo::META))
                                                .on_click(cx.listener(move |this, _event, window, cx| {
                                                    this.dispatch(
                                                        crate::presentation::ui::action::UiAction::CancelSetupQuestionReply,
                                                        cx,
                                                    );
                                                    window.focus(&this.focus.clone(), cx);
                                                }))
                                                .child("Annuler"),
                                        ),
                                ),
                        )
                    })
                    .into_any_element()
            }
            Part::SetupChoice { resolved } | Part::SetupApproval { resolved } => {
                let resolution = resolved.clone();
                let pending = resolved.is_none();
                let approval = matches!(part, Part::SetupApproval { .. });
                let hover = theme.hover_wash();
                div()
                    .id(("setup-choice-card", message_index * 32 + part_index))
                    .w(px(metrics::CARD_WIDTH))
                    .max_w(px(metrics::BUBBLE_MAX_WIDTH))
                    .p(px(metrics::CARD_INSET))
                    .rounded(px(metrics::RADIUS_BUBBLE))
                    .bg(theme.card)
                    .border_1()
                    .border_color(theme.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_2))
                    .when_some(resolution, |this, label| {
                        this.child(
                            div()
                                .text_size(px(typo::META))
                                .text_color(theme.success)
                                .child(label),
                        )
                    })
                    .when(pending, |this| {
                        this.child(
                            div()
                                .text_size(px(typo::TINY))
                                .text_color(theme.ink_tertiary)
                                .child(if approval {
                                    "Review the proposed profile before Aucteris saves it."
                                } else {
                                    "Continue now, or keep the basic setup and do this later."
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(metrics::SPACE_2))
                                .child(
                                    div()
                                        .id(("setup-yes", message_index * 32 + part_index))
                                        .role(gpui::Role::Button)
                                        .aria_label(if approval {
                                            "Approve profile and save"
                                        } else {
                                            "Yes, continue setup"
                                        })
                                        .tab_index(0)
                                        .h(px(metrics::MENU_ROW))
                                        .px(px(metrics::SPACE_3))
                                        .rounded_full()
                                        .bg(theme.accent)
                                        .text_color(theme.on_accent)
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .text_size(px(typo::META))
                                        .on_click(cx.listener(move |this, _event, window, cx| {
                                            if approval {
                                                this.approve_bot_setup(
                                                    chat_index,
                                                    message_index,
                                                    part_index,
                                                    window,
                                                    cx,
                                                );
                                            } else {
                                                this.choose_bot_setup(
                                                    chat_index,
                                                    message_index,
                                                    part_index,
                                                    true,
                                                    window,
                                                    cx,
                                                );
                                            }
                                        }))
                                        .child(if approval {
                                            "Approve and save"
                                        } else {
                                            "Yes, continue setup"
                                        }),
                                )
                                .child(
                                    div()
                                        .id(("setup-later", message_index * 32 + part_index))
                                        .role(gpui::Role::Button)
                                        .aria_label(if approval {
                                            "Request profile changes"
                                        } else {
                                            "No, later"
                                        })
                                        .tab_index(0)
                                        .h(px(metrics::MENU_ROW))
                                        .px(px(metrics::SPACE_3))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(theme.hairline)
                                        .text_color(theme.ink_secondary)
                                        .hover(move |style| style.bg(hover))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .text_size(px(typo::META))
                                        .on_click(cx.listener(move |this, _event, window, cx| {
                                            if approval {
                                                this.request_bot_setup_changes(
                                                    chat_index,
                                                    message_index,
                                                    part_index,
                                                    window,
                                                    cx,
                                                );
                                            } else {
                                                this.choose_bot_setup(
                                                    chat_index,
                                                    message_index,
                                                    part_index,
                                                    false,
                                                    window,
                                                    cx,
                                                );
                                            }
                                        }))
                                        .child(if approval {
                                            "Request changes"
                                        } else {
                                            "No, later"
                                        }),
                                ),
                        )
                    })
                    .into_any_element()
            }
            Part::Approval {
                kicker,
                title,
                detail,
                request,
                choices,
                resolved,
                ..
            } => {
                let pending = resolved.is_none() && request.is_some();
                let resolution = resolved.clone();
                let buttons = choices.clone();
                // One primary action only: the first way to allow. Other allow
                // options are secondary, and Deny never looks like the default.
                let primary_choice = buttons
                    .iter()
                    .position(|(_, choice)| !matches!(choice, PermissionChoice::Deny));
                let hover = theme.hover_wash();
                let danger_wash = theme.danger.opacity(0.10);
                div()
                    .id(("approval-card", message_index * 32 + part_index))
                    .w(px(metrics::CARD_WIDTH))
                    .max_w(px(metrics::BUBBLE_MAX_WIDTH))
                    .p(px(metrics::CARD_INSET))
                    .rounded(px(metrics::RADIUS_BUBBLE))
                    .bg(theme.card)
                    .border_1()
                    .border_color(theme.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_1))
                    .child(
                        div()
                            .text_size(px(typo::TINY))
                            .text_color(theme.ink_secondary)
                            .child(kicker.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(typo::BODY))
                            .text_color(theme.ink)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(typo::META))
                            .text_color(theme.ink_tertiary)
                            .child(detail.clone()),
                    )
                    .child(
                        div()
                            .mt(px(metrics::SPACE_1))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(metrics::SPACE_2))
                            .when_some(resolution, |this, resolution| {
                                this.child(
                                    div()
                                        .text_size(px(typo::META))
                                        .text_color(theme.success)
                                        .child(resolution),
                                )
                            })
                            .when(pending, |this| {
                                this.children(buttons.iter().enumerate().map(
                                    |(choice_index, (label, choice))| {
                                        let deny = matches!(choice, PermissionChoice::Deny);
                                        let primary = !deny
                                            && primary_choice == Some(choice_index);
                                        let focus = theme.focus;
                                        div()
                                            .id((
                                                "approval-choice",
                                                message_index * 512
                                                    + part_index * 16
                                                    + choice_index,
                                            ))
                                            .role(gpui::Role::Button)
                                            .aria_label(format!("Permission choice: {label}"))
                                            .tab_index(0)
                                            .focus_visible(move |style| {
                                                style.border_1().border_color(focus)
                                            })
                                            .h(px(metrics::MENU_ROW))
                                            .px(px(metrics::SPACE_3))
                                            .rounded_full()
                                            .when(primary, |this| {
                                                this.bg(theme.accent).text_color(theme.on_accent)
                                            })
                                            .when(!primary && !deny, |this| {
                                                this.border_1()
                                                    .border_color(theme.hairline)
                                                    .text_color(theme.ink_secondary)
                                                    .hover(move |style| style.bg(hover))
                                            })
                                            .when(deny, |this| {
                                                this.text_color(theme.danger)
                                                    .hover(move |style| style.bg(danger_wash))
                                            })
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .text_size(px(typo::META))
                                            .on_click(cx.listener(
                                                move |this, _event, _window, cx| {
                                                    this.dispatch(crate::presentation::ui::action::UiAction::AnswerApproval { chat: chat_index, message: message_index, part: part_index, choice: choice_index }, cx)
                                                },
                                            ))
                                            .child(label.clone())
                                    },
                                ))
                            }),
                    )
                    .into_any_element()
            }
            Part::Question {
                request,
                index,
                header,
                question,
                options,
                multi_select,
                allow_free_text,
                selected,
                resolved,
                ..
            } => {
                let pending = resolved.is_none();
                let resolution = resolved.clone();
                let options = options.clone();
                let selected = selected.clone();
                let request = *request;
                let question_index = *index;
                let multi = *multi_select;
                let free_text = *allow_free_text;
                div()
                    .id(("question-card", message_index * 32 + part_index))
                    .w(px(metrics::CARD_WIDTH))
                    .max_w(px(metrics::BUBBLE_MAX_WIDTH))
                    .p(px(metrics::CARD_INSET))
                    .rounded(px(metrics::RADIUS_BUBBLE))
                    .bg(theme.card)
                    .border_1()
                    .border_color(theme.hairline)
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_1))
                    .child(
                        div()
                            .text_size(px(typo::TINY))
                            .text_color(theme.ink_tertiary)
                            .child(header.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(typo::BODY))
                            .text_color(theme.ink)
                            .child(question.clone()),
                    )
                    .child(
                        div()
                            .mt(px(metrics::SPACE_1))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(metrics::SPACE_2))
                            .when_some(resolution, |this, resolution| {
                                this.child(
                                    div()
                                        .text_size(px(typo::META))
                                        .text_color(theme.success)
                                        .child(resolution),
                                )
                            })
                            .when(pending, |this| {
                                this.children(options.iter().enumerate().map(
                                    |(option_index, option)| {
                                        let chosen = selected.iter().any(|s| s == option);
                                        let focus = theme.focus;
                                        div()
                                            .id((
                                                "question-option",
                                                message_index * 512
                                                    + part_index * 16
                                                    + option_index,
                                            ))
                                            .role(if *multi_select {
                                                gpui::Role::CheckBox
                                            } else {
                                                gpui::Role::Button
                                            })
                                            .aria_label(option.clone())
                                            .aria_selected(chosen)
                                            .tab_index(0)
                                            .focus_visible(move |style| {
                                                style.border_1().border_color(focus)
                                            })
                                            .h(px(metrics::MENU_ROW))
                                            .px(px(metrics::SPACE_3))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(if chosen {
                                                theme.ink
                                            } else {
                                                theme.hairline
                                            })
                                            .when(chosen, |this| {
                                                this.bg(theme.ink.opacity(0.06))
                                            })
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .text_size(px(typo::META))
                                            .text_color(theme.ink_secondary)
                                            .on_click(cx.listener(
                                                move |this, _event, _window, cx| {
                                                    this.dispatch(crate::presentation::ui::action::UiAction::AnswerQuestionChoice { chat: chat_index, message: message_index, part: part_index, option: option_index }, cx)
                                                },
                                            ))
                                            .child(option.clone())
                                    },
                                ))
                                .when(multi, |this| {
                                    this.child(
                                        div()
                                            .id(("question-send", message_index * 32 + part_index))
                                            .role(gpui::Role::Button)
                                            .aria_label("Send selected answers")
                                            .tab_index(0)
                                            .focus_visible({
                                                let focus = theme.focus;
                                                move |style| style.border_1().border_color(focus)
                                            })
                                            .h(px(metrics::MENU_ROW))
                                            .px(px(metrics::SPACE_3))
                                            .rounded_full()
                                            .bg(theme.accent)
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .text_size(px(typo::META))
                                            .text_color(theme.on_accent)
                                            .on_click(cx.listener(
                                                move |this, _event, _window, cx| {
                                                    this.dispatch(crate::presentation::ui::action::UiAction::AnswerQuestionMulti { chat: chat_index, message: message_index, part: part_index }, cx)
                                                },
                                            ))
                                            .child("Send"),
                                    )
                                })
                                .when(free_text, |this| {
                                    this.child(
                                        div()
                                            .id(("question-type", message_index * 32 + part_index))
                                            .h(px(metrics::MENU_ROW))
                                            .px(px(metrics::SPACE_3))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(theme.hairline)
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .text_size(px(typo::META))
                                            .text_color(theme.ink_secondary)
                                            .on_click(cx.listener(
                                                move |this, _event, window, cx| {
                                                    this.free_text_question =
                                                        Some((request, question_index));
                                                    cx.notify();
                                                    window.focus(&this.focus, cx);
                                                },
                                            ))
                                            .child("Type an answer"),
                                    )
                                })
                            }),
                    )
                    .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }
}
