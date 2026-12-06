use std::rc::Rc;

use freya::prelude::*;
use oneclient_core::rust_clients::{
    self, RustClient, RustClientId, SupportedState, supported_platform,
};

use super::{section_header, settings_page};
use crate::components::{Button, Icon, IconType};
use crate::hooks::{use_dispatch, use_link_confirm, use_rust_client_download};
use crate::i18n::{t, tf};
use crate::launcher;
use crate::layout::SearchItem;
use crate::platform;
use crate::theme::{colors, rounded, text_size};
use crate::Route;

/// Both the release lookup and the on-disk check happen off the UI thread, so
/// the page renders a placeholder first instead of blocking on the network.
#[derive(Clone, PartialEq)]
enum Lookup {
    Loading,
    Ready(SupportedState),
    Failed(String),
}

impl Lookup {
    fn ready(&self) -> Option<&SupportedState> {
        match self {
            Lookup::Ready(state) => Some(state),
            _ => None,
        }
    }
}

#[derive(PartialEq)]
pub struct SettingsRustClients;

impl Component for SettingsRustClients {
    fn render(&self) -> impl IntoElement {
        let dispatch = use_dispatch();
        let pending_link = use_link_confirm();

        let lookups = use_state(Vec::<(RustClientId, Lookup)>::new);
        let download = use_rust_client_download();
        let busy = use_state(|| None::<RustClientId>);

        // Re-running the lookup is also the recovery path for a failed one, so
        // it is a plain closure the button below can call again.
        let refresh = {
            let mut lookups = lookups;
            move || {
                lookups.set(
                    rust_clients::CLIENTS
                        .iter()
                        .map(|client| (client.id, Lookup::Loading))
                        .collect(),
                );
                let mut lookups = lookups;
                spawn(async move {
                    let mut next = Vec::new();
                    for client in rust_clients::CLIENTS {
                        next.push((client.id, load(client.id).await));
                    }
                    lookups.set(next);
                });
            }
        };

        // `use_side_effect` runs on every render, so the first pass is the only
        // one that starts the lookup; the refresh button covers the rest.
        {
            let mut first = use_state(|| true);
            // The closure mutates the state it captured, so it is called as FnMut
            let mut refresh = refresh.clone();
            use_side_effect(move || {
                if *first.peek() {
                    first.set(false);
                    refresh();
                }
            });
        }

        let mut refresh_again = refresh;
        let refresh_button = Button::new()
            .secondary()
            .on_press(move |_| refresh_again())
            .child(Icon::new(IconType::RefreshCcw02).size(14.))
            .text(t("oneclient.settings.rust_clients.refresh"));

        if supported_platform().is_none() {
            return settings_page()
                .child(section_header(t("oneclient.settings.rust_clients.section")))
                .child(unsupported_notice())
                .into_element();
        }

        let mut page = settings_page()
            .child(section_header(t("oneclient.settings.rust_clients.section")))
            .child(
                label()
                    .text(t("oneclient.settings.rust_clients.intro"))
                    .font_size(text_size(12.))
                    .max_lines(3)
                    .color(colors::fg_secondary()),
            );

        for client in rust_clients::CLIENTS {
            let snapshot = lookups.read();
            let lookup = snapshot
                .iter()
                .find(|(id, _)| *id == client.id)
                .map(|(_, lookup)| lookup.clone())
                .unwrap_or(Lookup::Loading);
            drop(snapshot);

            // Only the card being downloaded shows a bar
            let progress = download
                .as_ref()
                .filter(|download| download.client == client.id)
                .map(|download| (download.current, download.total));

            let reload = {
                let mut lookups = lookups;
                let id = client.id;
                Rc::new(move || {
                    let mut lookups = lookups;
                    spawn(async move {
                        let next = load(id).await;
                        let mut current = lookups.peek().clone();
                        match current.iter_mut().find(|(entry, _)| *entry == id) {
                            Some(entry) => entry.1 = next,
                            None => current.push((id, next)),
                        }
                        lookups.set(current);
                    });
                }) as Rc<dyn Fn()>
            };

            page = page.child(client_card(
                client,
                &lookup,
                busy,
                progress,
                dispatch.clone(),
                pending_link,
                reload,
            ));
        }

        page.child(
            rect()
                .horizontal()
                .width(Size::fill())
                .padding(Gaps::new(16., 0., 0., 0.))
                .child(refresh_button),
        )
        .into_element()
    }
}

async fn load(client: RustClientId) -> Lookup {
    let Ok(state) = launcher::state() else {
        return Lookup::Failed(t("oneclient.common.unknown_error").to_string());
    };
    match rust_clients::status(&state.services.requester, client).await {
        Ok(state) => Lookup::Ready(state),
        Err(err) => Lookup::Failed(err.to_string()),
    }
}

fn unsupported_notice() -> impl IntoElement {
    rect()
        .vertical()
        .width(Size::fill())
        .spacing(4.)
        .padding(Gaps::new_all(16.))
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .child(
            label()
                .text(t("oneclient.settings.rust_clients.unsupported.title"))
                .font_size(text_size(14.))
                .color(colors::fg_primary()),
        )
        .child(
            label()
                .text(t("oneclient.settings.rust_clients.unsupported.body"))
                .font_size(text_size(12.))
                .color(colors::fg_secondary()),
        )
}

fn status_text(lookup: &Lookup) -> String {
    match lookup {
        Lookup::Loading => t("oneclient.settings.rust_clients.status.loading").to_string(),
        Lookup::Failed(_) => t("oneclient.settings.rust_clients.status.failed").to_string(),
        Lookup::Ready(SupportedState::LinkOnly) => {
            t("oneclient.settings.rust_clients.status.link_only").to_string()
        }
        Lookup::Ready(SupportedState::NotSupported) => {
            t("oneclient.settings.rust_clients.status.not_supported").to_string()
        }
        Lookup::Ready(SupportedState::Installed { latest: None, .. }) => {
            t("oneclient.settings.rust_clients.status.installed").to_string()
        }
        Lookup::Ready(SupportedState::Installed { latest: Some(version), .. }) => {
            tf("oneclient.settings.rust_clients.status.outdated", &[version])
        }
        Lookup::Ready(SupportedState::Available { tag, size }) => {
            tf(
                "oneclient.settings.rust_clients.status.available",
                &[tag, size],
            )
        }
    }
}

/// One project, one card: what it is and the single action that makes sense for
/// it. Installable projects get a download button, the rest a link out — never
/// a download the launcher could not verify.
fn client_card(
    client: &'static RustClient,
    lookup: &Lookup,
    busy: State<Option<RustClientId>>,
    progress: Option<(u64, u64)>,
    dispatch: crate::Actions,
    pending_link: State<Option<String>>,
    // Re-reads the card after an install, so it stops offering "Install"
    reload: Rc<dyn Fn()>,
) -> impl IntoElement {
    let description = match client.id {
        RustClientId::Pomme => t("oneclient.settings.rust_clients.pomme.description"),
        RustClientId::Horizon => t("oneclient.settings.rust_clients.horizon.description"),
    };
    // The platform was checked before the page rendered any card
    let installed_path = match lookup.ready() {
        Some(SupportedState::Installed { path, .. }) => Some(path.clone()),
        _ => None,
    };
    let installed = installed_path.is_some();
    // An install that is already current only needs reinstalling if it breaks,
    // so the button stops advertising an update that is not there
    let outdated = matches!(
        lookup.ready(),
        Some(SupportedState::Installed { latest: Some(_), .. })
    );

    let action: Element = if client.installable() {
        let installing = *busy.read() == Some(client.id);
        // A current install has nothing to do, so the button says so rather
        // than offering a reinstall that would only re-download the same build
        let label = if installing {
            t("oneclient.settings.rust_clients.action.installing")
        } else if outdated {
            t("oneclient.settings.rust_clients.action.update")
        } else if installed {
            t("oneclient.settings.rust_clients.action.installed")
        } else {
            t("oneclient.settings.rust_clients.action.install")
        };

        let loading = matches!(lookup, Lookup::Loading);
        let mut busy = busy;
        // The install handler consumes its copy; Play needs its own
        let dispatch_for_play = dispatch.clone();
        let dispatch = dispatch;
        let id = client.id;
        let reload_after_install = reload.clone();
        let start = move |_| {
            if *busy.peek() == Some(id) {
                return;
            }
            busy.set(Some(id));
            let dispatch = dispatch.clone();
            let reload_after_install = reload_after_install.clone();
            spawn(async move {
                let result = match launcher::state() {
                    Ok(state) => {
                        rust_clients::install(&state.services.requester, &state.services.events, id)
                            .await
                    }
                    Err(err) => Err(err),
                };
                busy.set(None);
                if result.is_ok() {
                    reload_after_install();
                }
                match result {
                    Ok(installed) => dispatch
                        .notify(t("oneclient.settings.rust_clients.installed.title"))
                        .body(tf(
                            "oneclient.settings.rust_clients.installed.body",
                            &[&rust_clients::version_label(&installed.tag)],
                        ))
                        .info()
                        .icon(IconType::CheckCircle)
                        .toast_only()
                        .send(),
                    Err(err) => dispatch
                        .notify(t("oneclient.settings.rust_clients.failed.title"))
                        .body(err.to_string())
                        .error()
                        .toast_only()
                        .send(),
                }
            });
        };

        Button::new()
            .primary()
            .disabled(installing || loading || (installed && !outdated))
            .on_press(start)
            .child(Icon::new(if installing {
                IconType::Loading02
            } else if installed && !outdated {
                IconType::CheckCircle
            } else {
                IconType::Download01
            })
            .size(14.))
            .text(label)
            .into_element()
    } else {
        // Every outbound link goes through the confirmation overlay, so nothing
        // is opened silently from a settings page.
        let url = client.homepage.to_string();
        let mut pending_link = pending_link;
        Button::new()
            .secondary()
            .on_press(move |_| pending_link.set(Some(url.clone())))
            .child(Icon::new(IconType::LinkExternal01).size(14.))
            .text(t("oneclient.settings.rust_clients.action.open_site"))
            .into_element()
    };

    let meta = [client.license, client.target].join("  ·  ");

    let card = rect()
        .vertical()
        .width(Size::fill())
        .spacing(8.)
        .padding(Gaps::new_all(16.))
        .corner_radius(rounded(12.))
        .background(colors::page_elevated())
        .child(
            rect()
                .horizontal()
                .width(Size::fill())
                .cross_align(Alignment::Center)
                .spacing(12.)
                .child(
                    rect()
                        .vertical()
                        .width(Size::flex(1.0))
                        .spacing(3.)
                        .child(
                            rect()
                                .horizontal()
                                .cross_align(Alignment::Center)
                                .spacing(8.)
                                .child(
                                    label()
                                        .text(client.name)
                                        .font_size(text_size(15.))
                                        .font_weight(FontWeight::SEMI_BOLD)
                                        .color(colors::fg_primary()),
                                )
                                .child(badge(status_text(lookup), lookup)),
                        )
                        .child(
                            label()
                                .text(description)
                                .font_size(text_size(12.))
                                .max_lines(3)
                                .color(colors::fg_secondary()),
                        )
                        .child(
                            label()
                                .text(meta)
                                .font_size(text_size(11.))
                                .color(colors::fg_secondary()),
                        )
                        .maybe_child(progress.map(|(current, total)| {
                            download_progress(current, total)
                        })),
                )
                .child(action),
        );

    match installed_path {
        Some(path) => {
            let to_launch = path.clone();
            let to_reveal = path;
            let mut dispatch = dispatch_for_play;
            let name = client.name;
            let play = move |_| {
                if let Err(err) = platform::launch_executable(to_launch.clone()) {
                    tracing::warn!(%err, "could not start {name}");
                    dispatch
                        .notify(t("oneclient.settings.rust_clients.launch_failed.title"))
                        .body(format!("{name}: {err}"))
                        .error()
                        .toast_only()
                        .send();
                }
            };

            card.child(
                rect()
                    .horizontal()
                    .spacing(8.)
                    .child(
                        Button::new()
                            .primary()
                            .small()
                            .on_press(play)
                            .child(Icon::new(IconType::Play).size(13.))
                            .text(t("oneclient.settings.rust_clients.action.play")),
                    )
                    .child(
                        Button::new()
                            .ghost()
                            .small()
                            .on_press(move |_| platform::reveal_file(to_reveal.clone()))
                            .child(Icon::new(IconType::Folder).size(13.))
                            .text(t("oneclient.settings.rust_clients.action.show_folder")),
                    ),
            )
            .into_element()
        }
        None => card.into_element(),
    }
}

/// A bar plus the numbers, so a slow download is distinguishable from a stuck
/// one. Sized like the storage scan's, which is the launcher's usual progress
/// treatment.
fn download_progress(current: u64, total: u64) -> impl IntoElement {
    let fraction = if total == 0 {
        0.0
    } else {
        current as f32 / total as f32
    };

    rect()
        .vertical()
        .width(Size::fill())
        .spacing(4.)
        .padding(Gaps::new(4., 0., 0., 0.))
        .child(
            rect()
                .width(Size::fill())
                .height(Size::px(4.))
                .corner_radius(rounded(2.))
                .background(colors::component_bg())
                .child(
                    rect()
                        .width(Size::percent(fraction.clamp(0.0, 1.0) * 100.))
                        .height(Size::fill())
                        .corner_radius(rounded(2.))
                        .background(colors::brand()),
                ),
        )
        .child(
            label()
                .text(tf(
                    "oneclient.settings.rust_clients.downloading",
                    &[&rust_clients::human_size(current), &rust_clients::human_size(total)],
                ))
                .font_size(text_size(11.))
                .color(colors::fg_secondary()),
        )
}

/// Tinted by meaning, so the one actionable card stands out from the links
fn badge(status: String, lookup: &Lookup) -> impl IntoElement {
    let accent = match lookup {
        Lookup::Failed(_) => Some(colors::danger()),
        Lookup::Ready(SupportedState::Installed { .. }) => Some(colors::success()),
        Lookup::Ready(SupportedState::Available { .. }) => Some(colors::brand()),
        _ => None,
    };

    rect()
        .horizontal()
        .cross_align(Alignment::Center)
        .spacing(6.)
        .padding(Gaps::new_symmetric(2., 8.))
        .corner_radius(rounded(20.))
        .background(colors::ghost_overlay())
        .child(
            rect()
                .width(Size::px(5.))
                .height(Size::px(5.))
                .corner_radius(rounded(3.))
                .background(accent.unwrap_or_else(colors::fg_secondary)),
        )
        .child(
            label()
                .text(status)
                .font_size(text_size(11.))
                .color(colors::fg_secondary()),
        )
}

inventory::submit! {
    SearchItem {
        id: "rust_clients.overview",
        icon: IconType::Rocket02,
        title: "oneclient.settings.rust_clients.search.title",
        description: "oneclient.settings.rust_clients.search.description",
        keywords: &["rust", "pomme", "horizon", "native", "minecraft rust edition"],
        route: Route::SettingsRustClients {},
    }
}
