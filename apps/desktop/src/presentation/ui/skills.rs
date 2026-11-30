//! App-owned skills bank and discovered harness skills.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::*, px,
};

use crate::infrastructure::skills::Skill;
use crate::presentation::theme::{Theme, metrics, text as typo};
use crate::presentation::ui::shell::Shell;
use crate::presentation::ui::widgets;

pub(crate) fn matches_query(skill: &Skill, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || skill.name.to_lowercase().contains(&query)
        || skill.description.to_lowercase().contains(&query)
}

fn preferred_skill_source(skill: &Skill) -> Option<(&'static str, &std::path::PathBuf)> {
    skill
        .source_paths
        .first()
        .map(|(source, path)| (*source, path))
}

pub(crate) fn source_needs_update(skill: &Skill, source: &str) -> bool {
    let source_hash = skill
        .source_hashes
        .iter()
        .find(|(label, _)| *label == source)
        .map(|(_, hash)| hash.as_str());
    skill
        .installed_hash
        .as_deref()
        .zip(source_hash)
        .is_some_and(|(installed, current)| installed != current)
}

pub(crate) fn metadata(skill: &Skill, installed: bool) -> String {
    if installed {
        let owner = skill.owner.as_deref().unwrap_or("Aucteris");
        if owner == "Aucteris" {
            "Skill · Aucteris".to_string()
        } else {
            format!("Skill · copié de {owner}")
        }
    } else {
        format!("Skill · {}", skill.sources.join(", "))
    }
}

impl Shell {
    pub(crate) fn connectors_page(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let mut accounts_by_toolkit = std::collections::HashMap::<String, usize>::new();
        for account in &self.composio_accounts {
            *accounts_by_toolkit
                .entry(account.toolkit_slug.to_lowercase())
                .or_default() += usize::from(account.status.eq_ignore_ascii_case("active"));
        }
        let mut cards = Vec::new();
        for (index, toolkit) in self
            .composio_catalog
            .iter()
            .take(if self.composio_show_all {
                usize::MAX
            } else {
                12
            })
            .enumerate()
        {
            let slug = toolkit.slug.clone();
            let count = accounts_by_toolkit
                .get(&slug.to_lowercase())
                .copied()
                .unwrap_or_default();
            let connected = count > 0;
            let can_connect = !toolkit.no_auth;
            let hover = theme.hover_wash();
            let mut card = div()
                .id(("composio-toolkit", index))
                .flex()
                .items_start()
                .gap(px(metrics::SPACE_2))
                .w_full()
                .min_w_0()
                .p(px(metrics::SPACE_3))
                .rounded(px(metrics::RADIUS_CARD))
                .bg(theme.card)
                .border_1()
                .border_color(theme.hairline);
            if let Some(logo) = toolkit
                .logo
                .as_deref()
                .filter(|url| url.starts_with("https://"))
            {
                card = card.child(
                    gpui::img(logo.to_string())
                        .size(px(34.))
                        .rounded(px(metrics::RADIUS_CONTROL)),
                );
            } else {
                card = card.child(widgets::icon("plug", 24.0, theme.ink_secondary));
            }
            let connect = div()
                .id(("composio-connect", index))
                .role(gpui::Role::Button)
                .tab_index(0)
                .px(px(metrics::SPACE_2))
                .py(px(metrics::SPACE_1))
                .rounded(px(metrics::RADIUS_CONTROL))
                .bg(if connected || !can_connect {
                    theme.raised
                } else {
                    theme.accent
                })
                .text_color(if connected || !can_connect {
                    theme.ink_secondary
                } else {
                    theme.ink
                })
                .text_size(px(typo::TINY))
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if connected {
                        this.refresh_composio(cx);
                    } else if can_connect {
                        this.connect_composio(slug.clone(), cx);
                    }
                }))
                .child(if connected {
                    "Gérer"
                } else if can_connect {
                    "Connecter"
                } else {
                    "Sans connexion"
                });
            card = card.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::PX_2))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(metrics::SPACE_2))
                            .child(
                                div()
                                    .text_size(px(typo::META))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink)
                                    .child(toolkit.name.clone()),
                            )
                            .child(connect),
                    )
                    .child(
                        div()
                            .text_size(px(typo::TINY))
                            .text_color(theme.ink_secondary)
                            .child(toolkit.description.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(typo::TINY))
                            .text_color(theme.ink_tertiary)
                            .child(format!("Connecteur · Par {}", toolkit.publisher)),
                    )
                    .when(connected, |row| {
                        row.child(
                            div()
                                .text_size(px(typo::TINY))
                                .text_color(theme.success)
                                .child(format!("{count} compte(s) connecté(s)")),
                        )
                    }),
            );
            cards.push(card.into_any_element());
        }
        let search = div()
            .id("composio-search")
            .role(gpui::Role::TextInput)
            .aria_label("Rechercher un connecteur")
            .aria_value(self.composio_query.clone())
            .aria_placeholder("Rechercher…")
            .tab_index(0)
            .w_full()
            .h(px(metrics::CONTROL_MD))
            .px(px(metrics::SPACE_2))
            .flex()
            .items_center()
            .rounded(px(metrics::RADIUS_CONTROL))
            .bg(theme.inset)
            .border_1()
            .border_color(theme.hairline)
            .text_size(px(typo::META))
            .text_color(if self.composio_query.is_empty() {
                theme.ink_tertiary
            } else {
                theme.ink
            })
            .child(if self.composio_query.is_empty() {
                "Rechercher un connecteur…".to_string()
            } else {
                self.composio_query.clone()
            });
        let body = if !self.composio_status.configured {
            div().w_full().py(px(metrics::SPACE_3)).text_size(px(typo::META)).text_color(theme.ink_tertiary).child("Configurez votre clé Platform dans Paramètres → Composio pour parcourir le catalogue.").into_any_element()
        } else if self.composio_loading {
            div()
                .w_full()
                .py(px(metrics::SPACE_3))
                .text_size(px(typo::META))
                .text_color(theme.ink_tertiary)
                .child("Chargement du catalogue Composio…")
                .into_any_element()
        } else if cards.is_empty() {
            div()
                .w_full()
                .py(px(metrics::SPACE_3))
                .text_size(px(typo::META))
                .text_color(theme.ink_tertiary)
                .child(if self.composio_error.is_some() {
                    "Impossible de charger les connecteurs."
                } else {
                    "Aucun connecteur ne correspond à cette recherche."
                })
                .into_any_element()
        } else {
            div()
                .w_full()
                .grid()
                .grid_cols(2)
                .gap(px(metrics::SPACE_2))
                .children(cards)
                .into_any_element()
        };
        let mut content = div()
            .id("composio-catalog-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(px(metrics::SPACE_4))
            .flex()
            .flex_col()
            .gap(px(metrics::SPACE_3))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(typo::SHEET_TITLE))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Connecteurs"),
                    )
                    .child(
                        div()
                            .id("composio-refresh")
                            .text_size(px(typo::TINY))
                            .text_color(theme.accent)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.refresh_composio(cx)))
                            .child("Actualiser"),
                    ),
            )
            .child(search);
        if !self.composio_catalog.is_empty() {
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(typo::BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Les plus utilisés"),
                    )
                    .child(
                        div()
                            .id("composio-show-all")
                            .text_size(px(typo::TINY))
                            .text_color(theme.accent)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.composio_show_all = !this.composio_show_all;
                                cx.notify();
                            }))
                            .child(if self.composio_show_all {
                                "Réduire"
                            } else {
                                "Tout afficher"
                            }),
                    ),
            );
        }
        if let Some(error) = self.composio_error.as_ref() {
            content = content.child(
                div()
                    .p(px(metrics::SPACE_2))
                    .rounded(px(metrics::RADIUS_CONTROL))
                    .bg(theme.control)
                    .text_size(px(typo::TINY))
                    .text_color(theme.danger_ink)
                    .child(error.clone()),
            );
        }
        content = content.child(body);
        if self.composio_status.configured {
            content = content.child(
                div()
                    .p(px(metrics::SPACE_2))
                    .rounded(px(metrics::RADIUS_CONTROL))
                    .bg(theme.control)
                    .text_size(px(typo::TINY))
                    .text_color(theme.ink_secondary)
                    .child("Les connexions restent locales. Les outils ne sont pas encore transmis aux agents; un transport local contrôlé par exécution est requis."),
            );
        }
        if !self.composio_accounts.is_empty() {
            let mut account_rows = Vec::new();
            for (index, account) in self.composio_accounts.iter().enumerate() {
                if !account.status.eq_ignore_ascii_case("active") {
                    continue;
                }
                let id = account.id.clone();
                let pending = self.composio_pending_disconnect.as_deref() == Some(&account.id);
                let action = if pending {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(metrics::SPACE_1))
                        .child(
                            div()
                                .id(("composio-confirm-disconnect", index))
                                .cursor_pointer()
                                .text_color(theme.danger_ink)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.disconnect_composio(id.clone(), cx)
                                }))
                                .child("Confirmer la déconnexion"),
                        )
                        .child(
                            div()
                                .id(("composio-cancel-disconnect", index))
                                .cursor_pointer()
                                .text_color(theme.ink_secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.composio_pending_disconnect = None;
                                    cx.notify();
                                }))
                                .child("Annuler"),
                        )
                        .into_any_element()
                } else {
                    div()
                        .id(("composio-request-disconnect", index))
                        .cursor_pointer()
                        .text_color(theme.ink_secondary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.composio_pending_disconnect = Some(id.clone());
                            cx.notify();
                        }))
                        .child("Déconnecter")
                        .into_any_element()
                };
                account_rows.push(
                    div()
                        .id(("composio-account", index))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(metrics::SPACE_2))
                        .p(px(metrics::SPACE_2))
                        .rounded(px(metrics::RADIUS_CONTROL))
                        .bg(theme.card)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    account
                                        .label
                                        .clone()
                                        .unwrap_or_else(|| account.toolkit_slug.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(typo::TINY))
                                        .text_color(theme.ink_tertiary)
                                        .child(account.toolkit_slug.clone()),
                                ),
                        )
                        .child(action)
                        .into_any_element(),
                );
            }
            content = content.child(
                div()
                    .mt(px(metrics::SPACE_3))
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_2))
                    .child(
                        div()
                            .text_size(px(typo::BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Comptes connectés"),
                    )
                    .children(account_rows),
            );
        }
        content.into_any_element()
    }

    pub(crate) fn skills_page(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let installed = self
            .skills
            .iter()
            .filter(|skill| skill.installed_path.is_some())
            .collect::<Vec<_>>();
        let external = self
            .skills
            .iter()
            .filter(|skill| skill.sources.iter().any(|source| *source != "Aucteris"))
            .collect::<Vec<_>>();
        let search_focus = self.skills_search_focus.clone();
        let search = div()
            .id("skills-search")
            .role(gpui::Role::TextInput)
            .aria_label("Rechercher un skill")
            .aria_value(self.skills_search.clone())
            .aria_placeholder("Rechercher un skill…")
            .tab_index(0)
            .focus_visible({
                let focus = theme.focus;
                move |style| style.border_1().border_color(focus)
            })
            .track_focus(&self.skills_search_focus)
            .on_click(cx.listener(move |_, _, window, cx| {
                window.focus(&search_focus, cx);
            }))
            .w_full()
            .h(px(metrics::CONTROL_MD))
            .px(px(metrics::SPACE_2))
            .flex()
            .items_center()
            .gap(px(metrics::SPACE_2))
            .rounded(px(metrics::RADIUS_CONTROL))
            .bg(theme.inset)
            .border_1()
            .border_color(theme.hairline)
            .text_size(px(typo::META))
            .text_color(if self.skills_search.is_empty() {
                theme.ink_tertiary
            } else {
                theme.ink
            })
            .child(widgets::icon("search", 14.0, theme.ink_tertiary))
            .child(if self.skills_search.is_empty() {
                "Rechercher un skill…".to_string()
            } else {
                self.skills_search.clone()
            });
        let detail_panel = self
            .selected_skill
            .as_ref()
            .and_then(|name| {
                self.skills
                    .iter()
                    .find(|skill| skill.name.eq_ignore_ascii_case(name))
            })
            .map(|skill| {
                let path = skill.installed_path.as_ref().unwrap_or(&skill.path);
                let text = std::fs::read_to_string(path.join("SKILL.md"))
                    .unwrap_or_else(|_| "Impossible de lire SKILL.md.".to_string());
                div()
                    .w(px(340.0))
                    .h_full()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .border_l_1()
                    .border_color(theme.hairline)
                    .p(px(metrics::SPACE_3))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(typo::BODY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(skill.name.clone()),
                            )
                            .child(
                                div()
                                    .id("skill-detail-close")
                                    .cursor_pointer()
                                    .child(widgets::icon("x", 14.0, theme.ink_secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.selected_skill = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .py(px(metrics::SPACE_1))
                            .text_size(px(typo::TINY))
                            .text_color(theme.ink_tertiary)
                            .child(metadata(skill, skill.installed_path.is_some())),
                    )
                    .child(
                        div()
                            .id("skill-detail-content")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .mt(px(metrics::SPACE_2))
                            .p(px(metrics::SPACE_2))
                            .rounded(px(metrics::RADIUS_CONTROL))
                            .bg(theme.inset)
                            .text_size(px(typo::TINY))
                            .child(text),
                    )
                    .into_any_element()
            });
        div()
            .size_full()
            .flex()
            .overflow_hidden()
            .child(
                div()
                    .id("skills-list-scroll")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .p(px(metrics::SPACE_4))
                    .flex()
                    .flex_col()
                    .gap(px(metrics::SPACE_4))
                    .child(
                        div()
                            .text_size(px(typo::SHEET_TITLE))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Skills"),
                    )
                    .child(search)
                    .when_some(self.skills_error.as_ref(), |view, error| {
                        view.child(
                            div()
                                .px(px(metrics::SPACE_2))
                                .py(px(metrics::SPACE_1))
                                .rounded(px(metrics::RADIUS_CONTROL))
                                .bg(theme.raised)
                                .text_size(px(typo::TINY))
                                .text_color(theme.danger)
                                .child(error.clone()),
                        )
                    })
                    .child(self.skills_section(
                        "Skills installés",
                        installed,
                        true,
                        self.skills_installed_limit,
                        theme,
                        cx,
                    ))
                    .child(self.skills_section(
                        "Vos skills",
                        external,
                        false,
                        self.skills_external_limit,
                        theme,
                        cx,
                    )),
            )
            .when_some(detail_panel, |view, panel| view.child(panel))
            .into_any_element()
    }

    fn skills_section(
        &self,
        title: &'static str,
        mut skills: Vec<&Skill>,
        installed: bool,
        limit: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        skills.retain(|skill| matches_query(skill, &self.skills_search));
        skills.sort_by_key(|skill| skill.name.to_lowercase());
        let total = skills.len();
        let visible = skills.into_iter().take(limit).collect::<Vec<_>>();
        let list = if visible.is_empty() {
            div()
                .w_full()
                .py(px(metrics::SPACE_3))
                .text_size(px(typo::META))
                .text_color(theme.ink_tertiary)
                .child(if self.skills_loading {
                    "Analyse des skills locaux…"
                } else if self.skills_search.is_empty() {
                    "Aucun skill dans cette liste."
                } else {
                    "Aucun skill ne correspond à la recherche."
                })
                .into_any_element()
        } else {
            let mut columns = [Vec::new(), Vec::new()];
            for (index, skill) in visible.into_iter().enumerate() {
                columns[index % 2].push(self.skill_row(skill, theme, cx, installed));
            }
            div()
                .w_full()
                .flex()
                .gap(px(metrics::SPACE_4))
                .children(
                    columns
                        .into_iter()
                        .map(|items| div().flex_1().min_w_0().flex().flex_col().children(items)),
                )
                .into_any_element()
        };
        let mut section = div().flex().flex_col().gap(px(metrics::SPACE_2)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(typo::BODY))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(typo::TINY))
                        .text_color(theme.ink_tertiary)
                        .child(format!("{total} skills")),
                ),
        );
        section = section.child(list);
        if total > limit || limit > 12 {
            let next_limit = if limit > 12 { 12 } else { usize::MAX };
            section = section.child(
                div().w_full().flex().justify_end().child(
                    div()
                        .id(if installed {
                            "installed-show-all"
                        } else {
                            "external-show-all"
                        })
                        .px(px(metrics::SPACE_2))
                        .py(px(metrics::SPACE_1))
                        .rounded(px(metrics::RADIUS_CONTROL))
                        .text_size(px(typo::META))
                        .text_color(theme.ink_secondary)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover_wash()))
                        .child(if limit > 12 {
                            "Réduire ↑"
                        } else {
                            "Tout afficher →"
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if installed {
                                this.skills_installed_limit = next_limit;
                            } else {
                                this.skills_external_limit = next_limit;
                            }
                            cx.notify();
                        })),
                ),
            );
        }
        section.into_any_element()
    }

    fn skill_row(
        &self,
        skill: &Skill,
        theme: &Theme,
        cx: &mut Context<Self>,
        installed: bool,
    ) -> AnyElement {
        let selected = self
            .selected_skill
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(&skill.name));
        let row_hover = theme.hover_wash();
        let mut marks = div().relative().size(px(26.0)).flex_shrink_0();
        for (index, source) in skill.sources.iter().take(3).enumerate() {
            let initials = source.chars().next().unwrap_or('A').to_string();
            let tone = source_color(source);
            marks = marks.child(
                div()
                    .absolute()
                    .left(px(index as f32 * 10.0))
                    .top_0()
                    .size(px(22.0))
                    .rounded(px(metrics::RADIUS_CONTROL))
                    .bg(tone)
                    .border_1()
                    .border_color(theme.bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(typo::TINY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(gpui::rgb(0xffffff))
                    .child(initials),
            );
        }
        let name = skill.name.clone();
        let mut row = div()
            .id(format!("skill-row-{}", skill.name))
            .w_full()
            .min_w_0()
            .px(px(metrics::SPACE_2))
            .py(px(metrics::SPACE_2))
            .flex()
            .flex_col()
            .gap(px(metrics::PX_2))
            .border_b_1()
            .border_color(theme.hairline)
            .when(selected, |row| row.bg(theme.raised))
            .cursor_pointer()
            .hover(move |style| style.bg(row_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_skill = Some(name.clone());
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::SPACE_2))
                    .child(marks)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(typo::META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.ink)
                            .truncate()
                            .child(display_name(&skill.name)),
                    ),
            );
        row = row.child(
            div()
                .pl(px(34.0))
                .w_full()
                .truncate()
                .text_size(px(typo::TINY))
                .text_color(theme.ink_secondary)
                .child(skill.description.clone()),
        );
        let has_copy = skill.installed_hash.is_some();
        let selected_source = preferred_skill_source(skill);
        let source_path = selected_source.map(|(_, path)| path.clone());
        let update = selected_source.is_some_and(|(source, _)| source_needs_update(skill, source));
        let status = if installed {
            self.pending_skill_remove.as_deref() == Some(skill.name.as_str())
        } else {
            false
        };
        let action_label = if installed {
            if status { "Confirmer" } else { "Retirer" }
        } else if update {
            "Mettre à jour"
        } else if has_copy {
            "Ajouté"
        } else {
            "Ajouter"
        };
        let skill_name = skill.name.clone();
        let cancel_name = skill.name.clone();
        row.child(
            div()
                .pl(px(34.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(metrics::SPACE_2))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(typo::TINY))
                        .text_color(theme.ink_tertiary)
                        .child(metadata(skill, installed)),
                )
                .child(
                    div()
                        .id(format!("skill-action-{}", skill.name))
                        .px(px(metrics::SPACE_2))
                        .py(px(metrics::PX_2))
                        .rounded(px(metrics::RADIUS_CONTROL))
                        .text_size(px(typo::TINY))
                        .text_color(if installed || !has_copy || update {
                            theme.accent
                        } else {
                            theme.ink_tertiary
                        })
                        .when(!has_copy || update || installed, |button| {
                            button
                                .cursor_pointer()
                                .hover(|style| style.bg(theme.hover_wash()))
                        })
                        .child(action_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if installed {
                                if this.pending_skill_remove.as_deref() == Some(skill_name.as_str())
                                {
                                    this.remove_skill(&skill_name, cx);
                                } else {
                                    this.pending_skill_remove = Some(skill_name.clone());
                                    cx.notify();
                                }
                            } else if !has_copy || update {
                                if let Some(source_path) = &source_path {
                                    this.add_skill(&skill_name, source_path, cx);
                                }
                            }
                        })),
                )
                .when(status, |actions| {
                    actions.child(
                        div()
                            .id(format!("skill-cancel-{}", skill.name))
                            .px(px(metrics::SPACE_2))
                            .py(px(metrics::PX_2))
                            .rounded(px(metrics::RADIUS_CONTROL))
                            .text_size(px(typo::TINY))
                            .text_color(theme.ink_secondary)
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover_wash()))
                            .child("Annuler")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if this.pending_skill_remove.as_deref()
                                    == Some(cancel_name.as_str())
                                {
                                    this.pending_skill_remove = None;
                                    cx.notify();
                                }
                            })),
                    )
                }),
        )
        .into_any_element()
    }
}

fn source_color(source: &str) -> gpui::Hsla {
    match source {
        "Codex" => gpui::rgb(0x287b70).into(),
        "Claude" => gpui::rgb(0xd97757).into(),
        "OpenCode" => gpui::rgb(0x6c63b5).into(),
        "Gemini" => gpui::rgb(0x4285f4).into(),
        _ => gpui::rgb(0x627486).into(),
    }
}

fn display_name(name: &str) -> String {
    let spaced = name.replace(['-', '_'], " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{matches_query, metadata, preferred_skill_source, source_needs_update};
    use crate::infrastructure::skills::Skill;
    use std::path::PathBuf;

    fn example() -> Skill {
        Skill {
            name: "web-research".into(),
            description: "Find sources".into(),
            sources: vec!["Codex", "Claude"],
            source_paths: Vec::new(),
            source_hashes: Vec::new(),
            path: PathBuf::from("/tmp/web-research"),
            hash: String::new(),
            owner: None,
            installed_hash: None,
            installed_path: None,
        }
    }

    #[test]
    fn search_matches_name_or_description_case_insensitively() {
        let skill = example();
        assert!(matches_query(&skill, "WEB"));
        assert!(matches_query(&skill, "sources"));
        assert!(matches_query(&skill, " "));
        assert!(!matches_query(&skill, "pdf"));
    }

    #[test]
    fn default_import_source_is_the_first_discovered_source() {
        let mut skill = example();
        skill.source_paths = vec![
            ("Codex", PathBuf::from("/skills/codex/web-research")),
            ("Claude", PathBuf::from("/skills/claude/web-research")),
        ];

        let (source, path) = preferred_skill_source(&skill).unwrap();
        assert_eq!(source, "Codex");
        assert_eq!(path, &PathBuf::from("/skills/codex/web-research"));
    }

    #[test]
    fn update_check_uses_cached_hash_for_the_selected_source() {
        let mut skill = example();
        skill.source_hashes = vec![("Codex", "same".into()), ("Claude", "changed".into())];
        skill.installed_hash = Some("same".into());
        assert!(!source_needs_update(&skill, "Codex"));
        assert!(source_needs_update(&skill, "Claude"));
    }

    #[test]
    fn metadata_lists_aggregated_sources_and_app_ownership() {
        let mut skill = example();
        assert_eq!(metadata(&skill, false), "Skill · Codex, Claude");
        skill.owner = Some("Claude".into());
        assert_eq!(metadata(&skill, true), "Skill · copié de Claude");
        skill.owner = Some("Aucteris".into());
        assert_eq!(metadata(&skill, true), "Skill · Aucteris");
    }
}
