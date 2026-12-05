use freya::prelude::*;

use crate::components::{Button, Icon, IconType, OverlayPopup, TextInput};
use crate::hooks::{
    AddOfflineAccountForm, AddOfflineAccountIntent, AddOfflineAccountKeys,
    add_offline_account_form, mutation_err_text, mutation_is_running, try_accounts, use_accounts,
    use_add_offline_account, use_mutation_ok,
};
use crate::i18n::t;
use crate::theme::{colors, rounded, text_size};
use crate::ui::border_all_color;

const DIALOG_WIDTH_PX: f32 = 380.;

/// Bounds mirrored from `oneclient_auth::validate_offline_username`, so the
/// dialog can disable Add instead of round-tripping an error it already knows
/// about. The auth crate stays the authority: it validates on insert too.
const USERNAME_MIN: usize = 3;
const USERNAME_MAX: usize = 16;

pub(crate) fn username_is_valid(username: &str) -> bool {
    (USERNAME_MIN..=USERNAME_MAX).contains(&username.chars().count())
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// "Add offline account" dialog, shared by onboarding and Settings > Accounts.
///
/// It owns the whole flow - name, live UUID preview, the mutation, the inline
/// error - so both entry points stay identical and neither has to duplicate the
/// mutation plumbing. The caller only mounts it and decides when to unmount
/// (`on_done` fires once the account has been added).
#[derive(PartialEq)]
pub struct OfflineAccountDialog {
    on_done: EventHandler<()>,
    on_close: EventHandler<()>,
}

impl OfflineAccountDialog {
    #[must_use]
    pub fn new(
        on_done: impl Into<EventHandler<()>>,
        on_close: impl Into<EventHandler<()>>,
    ) -> Self {
        Self {
            on_done: on_done.into(),
            on_close: on_close.into(),
        }
    }
}

impl Component for OfflineAccountDialog {
    fn render(&self) -> impl IntoElement {
        let add_offline = use_add_offline_account();
        let accounts = try_accounts(&use_accounts()).unwrap_or_default();

        let mut form = use_state(|| AddOfflineAccountForm {
            username: String::new(),
            attempted: false,
            submitting: false,
        });

        // Long i18n key bound once: inlining it would blow the line limit
        let username_placeholder = t("oneclient.settings.accounts.offline.username_placeholder");

        let username_field: Writable<String> =
            Writable::from_state(form).map(|form| &form.username, |form| &mut form.username);

        // Read reactively, which is what makes the side effects below re-run
        // when the mutation settles
        let added = use_mutation_ok(&add_offline).is_some();
        let name = form.read().username.trim().to_string();
        let valid = username_is_valid(&name);
        let taken = valid
            && accounts
                .iter()
                .any(|account| account.username.eq_ignore_ascii_case(&name));
        let uuid_preview =
            (!name.is_empty()).then(|| oneclient_auth::offline_uuid(&name).to_string());

        // Only surface a failure once this dialog has actually tried, so
        // reopening it does not flash the previous attempt's error
        let attempted = form.read().attempted;
        let submitting = form.read().submitting;
        // Memoised so a running mutation makes this component re-render when it
        // flips state, not on every frame the spinner animation ticks
        let mut running = use_memo(move || mutation_is_running(&add_offline));
        let running = *running.read();
        let busy = submitting || running;
        let error = attempted
            .then(|| mutation_err_text(&add_offline))
            .flatten();

        // Close as soon as the account lands; the mutation already invalidated
        // the auth queries, so Continue / the account list update on their own
        let mut on_done = self.on_done.clone();
        use_side_effect(move || {
            if added {
                on_done.call(());
            }
        });

        // Inputs unlock once the attempt settles, whatever the outcome. The
        // next value is built before `set`, because `peek()`'s read guard must
        // not overlap the mutable borrow `set` takes.
        use_side_effect(move || {
            if !running && form.read().submitting {
                let settled =
                    add_offline_account_form(form.peek().clone(), AddOfflineAccountIntent::Settled);
                form.set(settled);
            }
        });

        // Text-only decisions are folded into strings here: `name` is moved into
        // the submit handler below.
        let hint = if taken {
            Some(t("oneclient.settings.accounts.offline.taken").to_string())
        } else if !name.is_empty() && !valid {
            Some(t("oneclient.settings.accounts.offline.username_hint").to_string())
        } else {
            None
        };
        let hint_color = if taken {
            colors::danger()
        } else {
            colors::fg_secondary()
        };

        let on_close = self.on_close.clone();
        let close = on_close.clone();
        // One submit path for the button and for Enter, so neither can skip the
        // guards or disagree about which name is being added
        let mut submit = EventHandler::new(move |()| {
            if !valid || taken || busy {
                return;
            }
            let submitting =
                add_offline_account_form(form.peek().clone(), AddOfflineAccountIntent::Submit);
            form.set(submitting);
            add_offline.mutate(AddOfflineAccountKeys { username: name.clone() });
        });
        let button_submit = submit.clone();

        OverlayPopup::new()
            .on_close(move |()| close.call(()))
            .child(
                rect()
                    .width(Size::window_percent(100.))
                    .height(Size::window_percent(100.))
                    .center()
                    .child(
                        rect()
                            .vertical()
                            .width(Size::px(DIALOG_WIDTH_PX))
                            .max_width(Size::window_percent(90.))
                            .spacing(16.)
                            .padding(Gaps::new_all(20.))
                            .corner_radius(rounded(16.))
                            .background(colors::page_elevated())
                            .border(border_all_color(1., colors::component_border()))
                            .child(
                                label()
                                    .text(t("oneclient.settings.accounts.offline.title"))
                                    .font_size(text_size(18.))
                                    .font_weight(FontWeight::SEMI_BOLD)
                                    .color(colors::fg_primary()),
                            )
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(6.)
                                    .child(field_label(t(
                                        "oneclient.settings.accounts.offline.username",
                                    )))
                                    .child(
                                        // Editing writes straight into the form Add
                                        // reads, so what was typed cannot diverge
                                        // from what gets submitted
                                        TextInput::new(username_field)
                                            .placeholder(username_placeholder)
                                            .auto_focus(true)
                                            .on_submit(move |_: String| submit.call(())),
                                    )
                                    .maybe_child(hint.map(|msg| {
                                        label()
                                            .text(msg)
                                            .font_size(text_size(11.))
                                            .color(hint_color)
                                            .into_element()
                                    })),
                            )
                            .child(
                                rect()
                                    .vertical()
                                    .width(Size::fill())
                                    .spacing(6.)
                                    .child(field_label("UUID"))
                                    .child(
                                        label()
                                            .text(uuid_preview.unwrap_or_else(|| "-".to_string()))
                                            .font_size(text_size(12.))
                                            .color(colors::fg_secondary()),
                                    ),
                            )
                            .map(error, |el, msg| {
                                el.child(
                                    rect()
                                        .horizontal()
                                        .width(Size::fill())
                                        .content(Content::Flex)
                                        .cross_align(Alignment::Center)
                                        .spacing(6.)
                                        .child(
                                            Icon::new(IconType::AlertTriangle)
                                                .size(13.)
                                                .color(colors::danger()),
                                        )
                                        .child(
                                            label()
                                                .text(msg)
                                                .font_size(text_size(12.))
                                                .width(Size::flex(1.0))
                                                .color(colors::danger()),
                                        ),
                                )
                            })
                            .child(
                                rect()
                                    .horizontal()
                                    .width(Size::fill())
                                    .main_align(Alignment::End)
                                    .spacing(8.)
                                    .child(
                                        Button::new()
                                            .ghost()
                                            .on_press(move |_| on_close.call(()))
                                            .text(t("oneclient.common.cancel")),
                                    )
                                    .child(
                                        Button::new()
                                            .primary()
                                            .enabled(!busy && valid && !taken)
                                            .on_press(move |_| button_submit.call(()))
                                            .child(Icon::new(IconType::Plus).size(16.))
                                            .text(t(
                                                "oneclient.settings.accounts.offline.confirm",
                                            )),
                                    ),
                            ),
                    ),
            )
    }
}

fn field_label(text: &str) -> impl IntoElement {
    label()
        .text(text.to_string())
        .font_size(text_size(11.))
        .font_weight(FontWeight::MEDIUM)
        .color(colors::fg_secondary())
}

#[cfg(test)]
mod tests {
    use super::username_is_valid;
    use crate::hooks::{AddOfflineAccountForm, AddOfflineAccountIntent, add_offline_account_form};

    fn empty_form() -> AddOfflineAccountForm {
        AddOfflineAccountForm {
            username: String::new(),
            attempted: false,
            submitting: false,
        }
    }

    #[test]
    fn an_attempt_stays_locked_until_it_settles() {
        let form = add_offline_account_form(
            AddOfflineAccountForm {
                username: "Steve".into(),
                ..empty_form()
            },
            AddOfflineAccountIntent::Submit,
        );
        assert!(form.attempted && form.submitting, "Add must not stay twice pressable");

        let settled = add_offline_account_form(form.clone(), AddOfflineAccountIntent::Settled);
        assert!(settled.attempted, "a failure stays visible after it settles");
        assert!(!settled.submitting);
    }

    #[test]
    fn editing_keeps_the_text_and_clears_the_lock() {
        let form = AddOfflineAccountForm {
            username: "Steve".into(),
            attempted: true,
            submitting: true,
        };
        let edited = add_offline_account_form(
            form,
            AddOfflineAccountIntent::Edit("Steve_2".into()),
        );
        assert_eq!(edited.username, "Steve_2");
        assert!(!edited.submitting);
        assert!(edited.attempted);
    }

    #[test]
    fn accepts_the_same_names_the_auth_crate_accepts() {
        for name in ["abc", "Steve", "Notch_99", "_underscore_", &"a".repeat(16)] {
            assert!(username_is_valid(name), "{name:?} must be accepted");
        }
    }

    #[test]
    fn rejects_what_the_auth_crate_rejects() {
        for name in [
            "",
            "ab",
            "a",
            &"a".repeat(17),
            "two words",
            "héllo",
            "dash-name",
            "dot.name",
        ] {
            assert!(!username_is_valid(name), "{name:?} must be rejected");
        }
    }
}
