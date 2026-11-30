//! The new/edit bot form: identity fields, mascot, runtime picker.

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px,
};

use crate::domain::model::{MascotShape, Presence};
use crate::presentation::theme::{Theme, metrics, text as typo};
use crate::presentation::ui::shell::Shell;
use crate::presentation::ui::widgets;

use super::{BotForm, Dialog, DialogShellPresentation, Field, PickerHost};

impl Shell {
    pub(super) fn bot_form_dialog(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
        form: &BotForm,
    ) -> AnyElement {
        let editing = form.editing();
        let header = self.dialog_header(
            theme,
            cx,
            if editing { "Edit bot" } else { "New bot" },
            Some(if editing {
                "The chat, the sidebar and the panel follow these fields the moment you save."
                    .to_string()
            } else {
                "It answers in this chat. You can change any of this later in its panel."
                    .to_string()
            }),
        );

        let name = self.labelled(
            theme,
            Field::Name.label(),
            None,
            self.form_field(theme, cx, form, Field::Name, false),
        );
        let role = self.labelled(
            theme,
            Field::Role.label(),
            None,
            self.form_field(theme, cx, form, Field::Role, false),
        );

        let personality = self.labelled(
            theme,
            Field::Personality.label(),
            Some("Character traits · Shift+Enter for a new line"),
            self.form_field(theme, cx, form, Field::Personality, false),
        );
        let response_style = self.labelled(
            theme,
            Field::ResponseStyle.label(),
            Some("How it communicates"),
            self.form_field(theme, cx, form, Field::ResponseStyle, false),
        );
        let working_method = self.labelled(
            theme,
            Field::WorkingMethod.label(),
            Some("How it approaches tasks"),
            self.form_field(theme, cx, form, Field::WorkingMethod, false),
        );
        let instructions = self.labelled(
            theme,
            Field::Instructions.label(),
            Some("Optional · Shift+Enter for a new line"),
            self.form_field(theme, cx, form, Field::Instructions, false),
        );

        let runtime_name = self.engine.runtime_label(&form.runtime);
        let hover = theme.hover_wash();
        let current_icon = crate::application::engine::Engine::runtime_icon(&form.runtime);
        let is_provider_open = form.provider.open;

        let provider_trigger = div()
            .id("form-provider-trigger")
            .role(gpui::Role::Button)
            .aria_label("Choose an agent provider")
            .tab_index(if editing { 6 } else { 3 })
            .focus_visible({
                let focus = theme.focus;
                move |style| style.border_1().border_color(focus)
            })
            .h(px(metrics::CONTROL_LG))
            .px(px(metrics::PX_10))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(metrics::RADIUS_CONTROL))
            .bg(theme.inset)
            .border_1()
            .border_color(if is_provider_open {
                theme.edge
            } else {
                theme.hairline
            })
            .cursor_pointer()
            .hover(move |style| style.bg(hover))
            .on_click(cx.listener(move |this, _event, _window, cx| {
                if let Some(Dialog::Bot(form)) = this.dialog.as_mut() {
                    form.provider.open = !form.provider.open;
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::SPACE_2))
                    .child(widgets::icon(current_icon, 16.0, theme.ink))
                    .child(
                        div()
                            .text_size(px(typo::BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .child(if runtime_name.is_empty() {
                                "Select Provider".to_string()
                            } else {
                                runtime_name
                            }),
                    ),
            )
            .child(widgets::icon(
                if is_provider_open {
                    "x"
                } else {
                    "chevron-down"
                },
                12.0,
                theme.ink_tertiary,
            ));

        let provider_section = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_2))
            .child(provider_trigger)
            .when(is_provider_open, |this| {
                this.child(
                    div()
                        .absolute()
                        .left(px(metrics::ZERO))
                        .right(px(metrics::ZERO))
                        .bottom(px(metrics::PX_42))
                        .child(self.provider_picker_view(
                            theme,
                            cx,
                            &form.provider,
                            &form.runtime,
                            PickerHost::Form,
                        )),
                )
            })
            .into_any_element();

        let mut swatches: Vec<AnyElement> = Vec::new();
        for slot in 0..8 {
            let color = theme.identity(slot);
            let selected = form.color == slot;
            swatches.push(
                div()
                    .id(("swatch", slot))
                    .role(gpui::Role::Button)
                    .aria_label(format!("Bot color {}", slot + 1))
                    .aria_selected(selected)
                    .tab_index(if editing { 7 } else { 4 } + slot as isize)
                    .focus_visible({
                        let focus = theme.focus;
                        move |style| style.border_1().border_color(focus)
                    })
                    .p(px(metrics::PX_2))
                    .rounded_full()
                    .border_1()
                    .border_color(if selected { theme.ink } else { theme.hairline })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        if let Some(Dialog::Bot(form)) = this.dialog.as_mut() {
                            form.color = slot;
                        }
                        cx.notify();
                    }))
                    .child(widgets::mascot(
                        form.mascot,
                        color,
                        Presence::Resting,
                        metrics::MASCOT_SWATCH,
                        100 + slot,
                    ))
                    .into_any_element(),
            );
        }

        let mut mascot_buttons: Vec<AnyElement> = Vec::new();
        for shape in MascotShape::ALL {
            let selected = form.mascot == shape;
            let shape_index = shape.index();
            mascot_buttons.push(
                div()
                    .id(("mascot-pick", shape_index))
                    .role(gpui::Role::Button)
                    .aria_label(format!("{} mascot", shape.id_str()))
                    .aria_selected(selected)
                    .tab_index(if editing { 15 } else { 12 } + shape_index as isize)
                    .focus_visible({
                        let focus = theme.focus;
                        move |style| style.border_1().border_color(focus)
                    })
                    .p(px(metrics::PX_2))
                    .rounded(px(metrics::RADIUS_CONTROL))
                    .border_1()
                    .border_color(if selected { theme.ink } else { theme.hairline })
                    .bg(if selected {
                        theme.hover_wash()
                    } else {
                        gpui::transparent_black()
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        if let Some(Dialog::Bot(form)) = this.dialog.as_mut() {
                            form.mascot = shape;
                        }
                        cx.notify();
                    }))
                    .child(widgets::mascot(
                        shape,
                        theme.identity(form.color),
                        Presence::Resting,
                        metrics::MASCOT_PICK,
                        200 + shape_index,
                    ))
                    .into_any_element(),
            );
        }

        let identity_preview = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(metrics::SPACE_2))
            .child(widgets::mascot(
                form.mascot,
                theme.identity(form.color),
                Presence::Resting,
                64.0,
                998,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::SPACE_2))
                    .children(swatches),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::SPACE_1))
                    .children(mascot_buttons),
            )
            .into_any_element();

        let identity_fields = div()
            .flex()
            .gap(px(metrics::SPACE_3))
            .child(div().flex_1().child(name))
            .child(div().w(px(metrics::ROLE_FIELD_WIDTH)).child(role))
            .into_any_element();

        let advanced_fields = div()
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_2))
            .child(personality)
            .child(response_style)
            .child(working_method)
            .into_any_element();
        let mut skill_choices = Vec::new();
        for (index, skill) in self
            .skills
            .iter()
            .filter(|skill| skill.installed_path.is_some())
            .enumerate()
        {
            let name = skill.name.clone();
            let action_name = name.clone();
            skill_choices.push(widgets::segment(
                ("bot-form-skill", index),
                &name,
                form.skills.iter().any(|selected| selected == &name),
                theme,
                cx.listener(move |this, _, _, cx| {
                    if let Some(crate::presentation::ui::dialog::Dialog::Bot(form)) =
                        this.dialog.as_mut()
                    {
                        if let Some(index) = form
                            .skills
                            .iter()
                            .position(|selected| selected == &action_name)
                        {
                            form.skills.remove(index);
                        } else {
                            form.skills.push(action_name.clone());
                        }
                    }
                    cx.notify();
                }),
            ));
        }
        let skills_section = div()
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_1))
            .child(
                div()
                    .text_size(px(typo::META))
                    .text_color(theme.ink_secondary)
                    .child("Skills"),
            )
            .when(skill_choices.is_empty(), |this| {
                this.child(
                    div()
                        .text_size(px(typo::TINY))
                        .text_color(theme.ink_tertiary)
                        .child("Aucun skill installé."),
                )
            })
            .children(skill_choices);
        let mut connector_choices = Vec::new();
        for (index, toolkit) in self.composio_catalog.iter().enumerate() {
            let slug = toolkit.slug.clone();
            let connected = self.composio_accounts.iter().any(|account| {
                account.status.eq_ignore_ascii_case("active")
                    && account.toolkit_slug.eq_ignore_ascii_case(&slug)
            });
            if !connected {
                continue;
            }
            let action_slug = slug.clone();
            connector_choices.push(widgets::segment(
                ("bot-form-composio", index),
                &toolkit.name,
                form.composio_connectors
                    .iter()
                    .any(|selected| selected.eq_ignore_ascii_case(&slug)),
                theme,
                cx.listener(move |this, _, _, cx| {
                    if let Some(crate::presentation::ui::dialog::Dialog::Bot(form)) =
                        this.dialog.as_mut()
                    {
                        if let Some(index) = form
                            .composio_connectors
                            .iter()
                            .position(|selected| selected.eq_ignore_ascii_case(&action_slug))
                        {
                            form.composio_connectors.remove(index);
                        } else {
                            form.composio_connectors.push(action_slug.clone());
                        }
                    }
                    cx.notify();
                }),
            ));
        }
        let connector_section = div()
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_1))
            .child(
                div()
                    .text_size(px(typo::META))
                    .text_color(theme.ink_secondary)
                    .child("Connecteurs (autorisations)"),
            )
            .child(
                div()
                    .text_size(px(typo::TINY))
                    .text_color(theme.ink_tertiary)
                    .child("Ces autorisations sont enregistrées, mais pas encore utilisables par l’agent."),
            )
            .when(connector_choices.is_empty(), |this| {
                this.child(
                    div()
                        .text_size(px(typo::TINY))
                        .text_color(theme.ink_tertiary)
                        .child("Aucun compte connecté. Consultez Plugins → Connecteurs."),
                )
            })
            .children(connector_choices);
        let sections = super::bot_form_sections(editing);
        let fields = div()
            .when(sections.identity_preview, |this| {
                this.child(identity_preview)
            })
            .child(identity_fields)
            .when(sections.instructions, |this| this.child(instructions))
            .when(sections.advanced_profile, |this| {
                this.child(advanced_fields)
            })
            .when(sections.provider, |this| {
                this.child(self.labelled(theme, "Model", None, provider_section))
            })
            .child(skills_section)
            .child(connector_section);
        let body = div()
            .id("dialog-body")
            .flex_1()
            // While the provider popover is open it lives inside this scroll
            // area; freezing the scroll keeps it attached to its trigger.
            .when(!form.provider.open, |this| this.overflow_y_scroll())
            .px(px(metrics::SPACE_4))
            .pb(px(metrics::SPACE_4))
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_2))
            .child(fields)
            .into_any_element();

        let can_submit = form.can_submit();
        let accent = theme.accent;
        let on_accent = theme.on_accent;
        let control = theme.control;
        let footer = div()
            .flex_shrink_0()
            .px(px(metrics::SPACE_4))
            .py(px(metrics::SPACE_3))
            .flex()
            .items_center()
            .gap(px(metrics::SPACE_2))
            .border_t_1()
            .border_color(theme.hairline)
            .child(
                div()
                    .flex_1()
                    .text_size(px(typo::TINY))
                    .text_color(theme.ink_tertiary)
                    .child(if editing {
                        "Enter saves · Tab moves · Esc cancels"
                    } else {
                        "Enter creates · Tab moves · Esc closes"
                    }),
            )
            .child(widgets::segment(
                ("form-cancel", 0),
                "Cancel",
                false,
                theme,
                cx.listener(|this, _event, window, cx| this.close_dialog(window, cx)),
            ))
            .child(
                div()
                    .id("form-create")
                    .role(gpui::Role::Button)
                    .aria_label(if editing { "Save bot" } else { "Create bot" })
                    .tab_index(if editing { 23 } else { 21 })
                    .focus_visible({
                        let focus = theme.focus;
                        move |style| style.border_1().border_color(focus)
                    })
                    .h(px(metrics::PX_26))
                    .px(px(metrics::SPACE_3))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .bg(if can_submit { accent } else { control })
                    .when(can_submit, |this| this.cursor_pointer())
                    .text_size(px(typo::TINY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if can_submit {
                        on_accent
                    } else {
                        theme.ink_tertiary
                    })
                    .on_click(
                        cx.listener(|this, _event, window, cx| this.commit_bot_form(window, cx)),
                    )
                    .child(if editing {
                        "Save changes"
                    } else {
                        "Create bot"
                    })
                    .into_any_element(),
            )
            .into_any_element();

        self.dialog_shell(
            theme,
            cx,
            DialogShellPresentation {
                width: 516.0,
                label: if editing { "Edit bot" } else { "Create bot" },
            },
            header,
            body,
            footer,
        )
    }
}
