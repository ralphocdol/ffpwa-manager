use super::Shared;
use super::info_row;
use crate::connector;
use crate::native;
use crate::settings;
use crate::ui::util::first_icon;
use adw::gtk;
use adw::prelude::*;
use adw::{gio, glib};
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn checked_time(seconds: u64) -> String {
    glib::DateTime::from_unix_local(seconds as i64)
        .and_then(|datetime| datetime.format("%Y-%m-%d %H:%M"))
        .map(|text| text.to_string())
        .unwrap_or_else(|_| "recently".to_string())
}

#[rustfmt::skip]
static RUNTIME_OPTIONS: [(&str, &str, &str); 4] = [
    ("runtime_enable_wayland", "Use Wayland", "Sets MOZ_ENABLE_WAYLAND for web apps"),
    ("runtime_use_xinput2", "Use XInput 2", "Sets GTK_USE_PORTAL for web apps"),
    ("runtime_use_portals", "Use desktop portals", "Sets GTK_USE_PORTAL for web apps"),
    ("always_patch", "Always patch runtime and profile", "Patch every time a web app launches"),
];

pub(super) struct Runtime {
    pub runtime_group: adw::PreferencesGroup,
    pub options: adw::PreferencesGroup,
    pub native_row: adw::ActionRow,
    pub reload: Rc<dyn Fn()>,
}

pub(super) fn build(shared: &Shared) -> Runtime {
    // Runtime options
    let options = adw::PreferencesGroup::builder()
        .title("Runtime options")
        .description(
            "firefoxpwa's own options. They apply to web apps the next time they are launched.",
        )
        .build();
    let option_rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    let generation = Rc::new(Cell::new(0u32));
    let installed_version: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let checking = Rc::new(Cell::new(false));
    // Filled in after the connector rows are built. reload() then reports
    // whether the configured connector actually works, not just exists.
    let connector_ui = shared.connector_ui.clone();

    // Versions / runtime
    let native_row = info_row("Version", "Loading…");
    let native_status = gtk::Label::builder()
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    native_status.add_css_class("dim-label");
    native_row.add_suffix(&native_status);
    let native_check = gtk::Button::builder()
        .label("Check for updates")
        .valign(gtk::Align::Center)
        .tooltip_text("Check the latest FirefoxPWA release")
        .sensitive(false)
        .build();
    native_row.add_suffix(&native_check);

    let refresh_native_check: Rc<dyn Fn()> = Rc::new({
        let native_status = native_status.clone();
        let native_check = native_check.clone();
        let installed_version = Rc::clone(&installed_version);
        let checking = Rc::clone(&checking);
        move || {
            let settings = settings::get();
            let remaining = native::update_check_remaining(settings.native_checked_at);
            let current = installed_version.borrow().clone();

            native_check.set_sensitive(current.is_some() && remaining.is_zero() && !checking.get());
            if checking.get() {
                native_check.set_tooltip_text(Some("Checking for updates…"));
            } else if let Some(checked_at) = settings.native_checked_at {
                let checked = checked_time(checked_at);
                let tooltip = if remaining.is_zero() {
                    format!("Last checked {checked}")
                } else {
                    let minutes = remaining.as_secs().div_ceil(60);
                    format!("Last checked {checked}. Check again in {minutes} min.")
                };
                native_check.set_tooltip_text(Some(&tooltip));
            } else {
                native_check.set_tooltip_text(Some("Check the latest FirefoxPWA release"));
            }

            let Some(current) = current else {
                native_status.set_visible(false);
                return;
            };
            if checking.get() {
                native_status.set_label("Checking…");
                native_status.set_visible(true);
            } else if let Some(latest) = settings.native_latest_version.as_deref() {
                let status = if native::is_newer_version(latest, &current) {
                    format!("{latest} available")
                } else {
                    "Up to date".to_string()
                };
                native_status.set_label(&status);
                native_status.set_visible(true);
            } else {
                native_status.set_visible(false);
            }
        }
    });

    let refresh_and_schedule: Rc<dyn Fn()> = Rc::new({
        let refresh = Rc::clone(&refresh_native_check);
        move || {
            refresh();
            let remaining = native::update_check_remaining(settings::get().native_checked_at);
            if !remaining.is_zero() {
                let refresh = Rc::clone(&refresh);
                glib::timeout_add_local_once(remaining, move || refresh());
            }
        }
    });

    native_check.connect_clicked({
        let dialog = shared.dialog.clone();
        let native_status = native_status.clone();
        let native_check = native_check.clone();
        let installed_version = Rc::clone(&installed_version);
        let generation = Rc::clone(&generation);
        let checking = Rc::clone(&checking);
        let refresh_and_schedule = Rc::clone(&refresh_and_schedule);
        move |_| {
            if installed_version.borrow().is_none() {
                return;
            }
            let id = generation.get();
            checking.set(true);
            native_check.set_sensitive(false);
            native_status.set_label("Checking…");
            native_status.set_tooltip_text(None);
            native_status.set_visible(true);

            glib::spawn_future_local({
                let dialog = dialog.clone();
                let generation = Rc::clone(&generation);
                let checking = Rc::clone(&checking);
                let refresh_and_schedule = Rc::clone(&refresh_and_schedule);
                async move {
                    let result = gio::spawn_blocking(native::latest_upstream_version).await;
                    checking.set(false);
                    let latest = match &result {
                        Ok(Ok(latest)) => Some(latest.clone()),
                        _ => None,
                    };
                    settings::set_native_update_check(native::unix_now(), latest);
                    if generation.get() == id {
                        match result {
                            Ok(Ok(_)) => {}
                            Ok(Err(error)) => {
                                dialog.add_toast(adw::Toast::new(&format!(
                                    "Could not check for updates: {error}"
                                )));
                            }
                            Err(_) => {
                                dialog.add_toast(adw::Toast::new("Could not check for updates"));
                            }
                        }
                    }
                    refresh_and_schedule();
                }
            });
        }
    });
    let runtime_row = info_row("Firefox runtime", "Loading…");
    let runtime_open = gtk::Button::builder()
        .icon_name(first_icon(&[
            "folder-open-symbolic",
            "document-open-symbolic",
        ]))
        .valign(gtk::Align::Center)
        .tooltip_text("Open runtime directory")
        .build();
    runtime_open.connect_clicked(|_| {
        let path = settings::get().data_dir().join("runtime");
        let _ = std::fs::create_dir_all(&path);
        let uri = gio::File::for_path(&path).uri();
        let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
    });
    let runtime_button = gtk::Button::builder()
        .label("Install")
        .valign(gtk::Align::Center)
        .tooltip_text("Download and install the Firefox runtime")
        .build();
    let runtime_link_button = gtk::Button::builder()
        .label("Link")
        .valign(gtk::Align::Center)
        .tooltip_text("Link a system Firefox as runtime (experimental)")
        .build();
    let runtime_uninstall_button = gtk::Button::builder()
        .label("Uninstall")
        .valign(gtk::Align::Center)
        .tooltip_text("Remove the installed Firefox runtime")
        .css_classes(["destructive-action"])
        .build();
    shared.action_buttons.add_widget(&runtime_button);
    shared.action_buttons.add_widget(&runtime_link_button);
    shared.action_buttons.add_widget(&runtime_uninstall_button);
    runtime_row.add_suffix(&runtime_open);
    runtime_row.add_suffix(&runtime_button);
    runtime_row.add_suffix(&runtime_link_button);
    runtime_row.add_suffix(&runtime_uninstall_button);
    runtime_link_button.set_visible(false);
    runtime_uninstall_button.set_visible(false);
    let linked_runtime = Rc::new(Cell::new(false));
    let runtime_group = adw::PreferencesGroup::builder()
        .title("Firefox runtime")
        .description("Download a runtime or link a system Firefox (experimental).")
        .build();
    runtime_group.add(&runtime_row);

    // (Re)loads versions and options from the connector
    let reload: Rc<dyn Fn()> = Rc::new({
        let native_row = native_row.clone();
        let native_status = native_status.clone();
        let native_check = native_check.clone();
        let installed_version = Rc::clone(&installed_version);
        let runtime_row = runtime_row.clone();
        let runtime_button = runtime_button.clone();
        let runtime_link_button = runtime_link_button.clone();
        let runtime_uninstall_button = runtime_uninstall_button.clone();
        let options = options.clone();
        let option_rows = Rc::clone(&option_rows);
        let generation = Rc::clone(&generation);
        let connector_ui = Rc::clone(&connector_ui);
        let scope_warning = shared.scope_warning.clone();
        let dialog = shared.dialog.clone();
        let linked_runtime = Rc::clone(&linked_runtime);
        let refresh_and_schedule = Rc::clone(&refresh_and_schedule);
        move || {
            scope_warning.set_revealed(settings::get().has_dir_env_mismatch());
            let id = generation.get() + 1;
            generation.set(id);

            native_row.set_subtitle("Loading…");
            native_status.set_visible(false);
            *installed_version.borrow_mut() = None;
            native_check.set_sensitive(false);
            native_check.set_tooltip_text(Some("Check the latest FirefoxPWA release"));
            runtime_row.set_subtitle("Loading…");
            runtime_button.set_sensitive(false);
            runtime_link_button.set_sensitive(false);
            runtime_uninstall_button.set_sensitive(false);
            for w in option_rows.borrow_mut().drain(..) {
                options.remove(&w);
            }
            let status = adw::ActionRow::builder().title("Loading…").build();
            options.add(&status);
            option_rows.borrow_mut().push(status.upcast());

            // Versions
            glib::spawn_future_local({
                let native_row = native_row.clone();
                let installed_version = Rc::clone(&installed_version);
                let runtime_row = runtime_row.clone();
                let runtime_button = runtime_button.clone();
                let runtime_link_button = runtime_link_button.clone();
                let runtime_uninstall_button = runtime_uninstall_button.clone();
                let generation = Rc::clone(&generation);
                let connector_ui = Rc::clone(&connector_ui);
                let linked_runtime = Rc::clone(&linked_runtime);
                let refresh_and_schedule = Rc::clone(&refresh_and_schedule);
                async move {
                    let result = gio::spawn_blocking(connector::system_versions).await;
                    if generation.get() != id {
                        return;
                    }
                    match result {
                        Ok(Ok((native, runtime))) => {
                            if let Some((row, help)) = connector_ui.borrow().as_ref() {
                                row.remove_css_class("error");
                                help.set_visible(false);
                            }
                            native_row.set_subtitle(native.as_deref().unwrap_or("Unknown"));
                            *installed_version.borrow_mut() = native.clone();
                            refresh_and_schedule();
                            let installed = runtime.is_some();
                            let is_flatpak =
                                crate::runtime::runtime() == crate::runtime::Runtime::Flatpak;
                            if linked_runtime.get() {
                                runtime_row.set_subtitle("Using linked system runtime");
                                runtime_button.set_visible(false);
                                runtime_uninstall_button.set_visible(false);
                                runtime_link_button.set_label("Unlink");
                                runtime_link_button
                                    .set_tooltip_text(Some("Remove the linked system runtime"));
                                runtime_link_button.set_visible(!is_flatpak);
                                runtime_link_button.set_sensitive(!is_flatpak);
                            } else if installed {
                                runtime_row.set_subtitle(
                                    &runtime.unwrap_or_else(|| "Installed".to_string()),
                                );
                                runtime_button.set_label("Reinstall");
                                runtime_button.set_visible(true);
                                runtime_button.set_sensitive(true);
                                runtime_button.set_tooltip_text(Some(
                                    "Download and install the Firefox runtime",
                                ));
                                runtime_uninstall_button.set_visible(true);
                                runtime_uninstall_button.set_sensitive(true);
                                runtime_link_button.set_visible(false);
                            } else {
                                runtime_row.set_subtitle("Not installed");
                                runtime_button.set_label("Install");
                                runtime_button.set_visible(true);
                                runtime_button.set_sensitive(true);
                                runtime_button.set_tooltip_text(Some(
                                    "Download and install the Firefox runtime",
                                ));
                                runtime_uninstall_button.set_visible(false);
                                runtime_link_button.set_label("Link");
                                runtime_link_button.set_tooltip_text(Some(
                                    "Link a system Firefox as runtime (experimental)",
                                ));
                                runtime_link_button.set_visible(!is_flatpak);
                                runtime_link_button.set_sensitive(!is_flatpak);
                            }
                        }
                        other => {
                            if let Some((row, help)) = connector_ui.borrow().as_ref() {
                                row.add_css_class("error");
                                help.set_visible(true);
                            }
                            let message = match other {
                                Ok(Err(e)) => e,
                                _ => "The task failed unexpectedly".to_string(),
                            };
                            native_row.set_subtitle(&message);
                            runtime_row.set_subtitle("Unknown");
                            runtime_button.set_sensitive(false);
                            runtime_link_button.set_sensitive(false);
                            runtime_uninstall_button.set_sensitive(false);
                        }
                    }
                }
            });

            // Options
            glib::spawn_future_local({
                let options = options.clone();
                let option_rows = Rc::clone(&option_rows);
                let generation = Rc::clone(&generation);
                let dialog = dialog.clone();
                let linked_runtime = Rc::clone(&linked_runtime);
                let runtime_row = runtime_row.clone();
                let runtime_button = runtime_button.clone();
                let runtime_link_button = runtime_link_button.clone();
                let runtime_uninstall_button = runtime_uninstall_button.clone();
                async move {
                    let result = gio::spawn_blocking(connector::get_config).await;
                    if generation.get() != id {
                        return;
                    }
                    for w in option_rows.borrow_mut().drain(..) {
                        options.remove(&w);
                    }

                    match result {
                        Ok(Ok(config)) => {
                            let config = Rc::new(RefCell::new(config));
                            let linked = config
                                .borrow()
                                .get("use_linked_runtime")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            linked_runtime.set(linked);
                            let is_flatpak =
                                crate::runtime::runtime() == crate::runtime::Runtime::Flatpak;
                            if linked {
                                runtime_row.set_subtitle("Using linked system runtime");
                                runtime_button.set_visible(false);
                                runtime_uninstall_button.set_visible(false);
                                runtime_link_button.set_label("Unlink");
                                runtime_link_button
                                    .set_tooltip_text(Some("Remove the linked system runtime"));
                                runtime_link_button.set_visible(!is_flatpak);
                                runtime_link_button.set_sensitive(!is_flatpak);
                            }
                            for &(key, title, subtitle) in RUNTIME_OPTIONS.iter() {
                                let Some(value) =
                                    config.borrow().get(key).and_then(|v| v.as_bool())
                                else {
                                    continue;
                                };
                                let row = adw::SwitchRow::builder()
                                    .title(title)
                                    .subtitle(subtitle)
                                    .build();
                                row.set_active(value);
                                row.connect_active_notify({
                                    let config = Rc::clone(&config);
                                    let options = options.clone();
                                    let dialog = dialog.clone();
                                    move |r| {
                                        let active = r.is_active();
                                        config.borrow_mut()[key] = serde_json::Value::Bool(active);
                                        let snapshot = config.borrow().clone();
                                        options.set_sensitive(false);

                                        let options = options.clone();
                                        let dialog = dialog.clone();
                                        glib::spawn_future_local(async move {
                                            let result = gio::spawn_blocking(move || {
                                                connector::set_config(snapshot)
                                            })
                                            .await;
                                            options.set_sensitive(true);
                                            match result {
                                                Ok(Ok(())) => {}
                                                Ok(Err(e)) => dialog.add_toast(adw::Toast::new(&e)),
                                                Err(_) => dialog
                                                    .add_toast(adw::Toast::new("Saving failed")),
                                            }
                                        });
                                    }
                                });
                                options.add(&row);
                                option_rows.borrow_mut().push(row.upcast());
                            }
                        }
                        other => {
                            let message = match other {
                                Ok(Err(e)) => e,
                                _ => "The task failed unexpectedly".to_string(),
                            };
                            let row = info_row("Could not read firefoxpwa options", &message);
                            options.add(&row);
                            option_rows.borrow_mut().push(row.upcast());
                        }
                    }
                }
            });
        }
    });

    // Runtime installation by the firefoxpwa-connector.
    runtime_button.connect_clicked({
        let dialog = shared.dialog.clone();
        let runtime_row = runtime_row.clone();
        let runtime_button = runtime_button.clone();
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&shared.on_changed);
        move |_| {
            let alert = adw::AlertDialog::builder()
                .heading("Install the runtime?")
                .body_use_markup(true)
                .body("Web apps need a separate Mozilla Firefox runtime where they will run. Pressing the button below will automatically download the unmodified Mozilla Firefox from the Mozilla servers and locally modify it with the required modifications.\n\nBy continuing, you agree to the Firefox <a href=\"https://www.mozilla.org/about/legal/terms/firefox/\">Terms of Use</a> and <a href=\"https://www.mozilla.org/privacy/firefox/\">Privacy Notice</a>. This can take several minutes.")
                .build();
            alert.add_response("cancel", "Cancel");
            alert.add_response("install", "Install the runtime");
            alert.set_response_appearance("install", adw::ResponseAppearance::Suggested);
            alert.set_default_response(Some("cancel"));
            alert.set_close_response("cancel");

            let dialog = dialog.clone();
            let runtime_row = runtime_row.clone();
            let runtime_button = runtime_button.clone();
            let reload = Rc::clone(&reload);
            let on_changed = Rc::clone(&on_changed);
            let parent = dialog.clone();
            alert.choose(Some(&parent), gio::Cancellable::NONE, move |response| {
                if response != "install" {
                    return;
                }

                let previous_label = runtime_button
                    .label()
                    .map(|label| label.to_string())
                    .unwrap_or_else(|| "Install".to_string());
                runtime_button.set_sensitive(false);
                runtime_button.set_label("Installing");
                runtime_row.set_subtitle("Installing… This can take several minutes.");

                let dialog = dialog.clone();
                let runtime_button = runtime_button.clone();
                let reload = Rc::clone(&reload);
                let on_changed = Rc::clone(&on_changed);
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(|| connector::install_runtime(false)).await;
                    match result {
                        Ok(Ok(())) => {
                            dialog.add_toast(adw::Toast::new("Firefox runtime installed"));
                            on_changed();
                        }
                        Ok(Err(e)) => {
                            runtime_button.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new(&e));
                        }
                        Err(_) => {
                            runtime_button.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new("Installing the runtime failed"));
                        }
                    }
                    reload();
                });
            });
        }
    });

    runtime_uninstall_button.connect_clicked({
        let dialog = shared.dialog.clone();
        let runtime_row = runtime_row.clone();
        let runtime_uninstall_button = runtime_uninstall_button.clone();
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&shared.on_changed);
        move |_| {
            let alert = adw::AlertDialog::builder()
                .heading("Uninstall runtime?")
                .body_use_markup(false)
                .body("This removes the installed Firefox runtime. Web apps will not run until a runtime is installed again.")
                .build();
            alert.add_response("cancel", "Cancel");
            alert.add_response("uninstall", "Uninstall");
            alert.set_response_appearance("uninstall", adw::ResponseAppearance::Destructive);
            alert.set_default_response(Some("cancel"));
            alert.set_close_response("cancel");

            let dialog = dialog.clone();
            let runtime_row = runtime_row.clone();
            let runtime_uninstall_button = runtime_uninstall_button.clone();
            let reload = Rc::clone(&reload);
            let on_changed = Rc::clone(&on_changed);
            let parent = dialog.clone();
            alert.choose(Some(&parent), gio::Cancellable::NONE, move |response| {
                if response != "uninstall" {
                    return;
                }

                let previous_label = runtime_uninstall_button
                    .label()
                    .map(|label| label.to_string())
                    .unwrap_or_else(|| "Uninstall".to_string());
                runtime_uninstall_button.set_sensitive(false);
                runtime_uninstall_button.set_label("Uninstalling");
                runtime_row.set_subtitle("Removing runtime…");

                let dialog = dialog.clone();
                let runtime_uninstall_button = runtime_uninstall_button.clone();
                let reload = Rc::clone(&reload);
                let on_changed = Rc::clone(&on_changed);
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(connector::uninstall_runtime).await;
                    match result {
                        Ok(Ok(())) => {
                            dialog.add_toast(adw::Toast::new("Runtime uninstalled"));
                            on_changed();
                        }
                        Ok(Err(e)) => {
                            runtime_uninstall_button.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new(&e));
                        }
                        Err(_) => {
                            runtime_uninstall_button.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new("Uninstalling runtime failed"));
                        }
                    }
                    reload();
                });
            });
        }
    });

    runtime_link_button.connect_clicked({
        let dialog = shared.dialog.clone();
        let runtime_row = runtime_row.clone();
        let runtime_link_button = runtime_link_button.clone();
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&shared.on_changed);
        let linked_runtime = Rc::clone(&linked_runtime);
        move |_| {
            let is_linked = linked_runtime.get();
            let (heading, body, confirm, appearance) = if is_linked {
                (
                    "Unlink system runtime?",
                    "This removes the linked system runtime. You can install a downloaded runtime afterwards.",
                    "Unlink",
                    adw::ResponseAppearance::Destructive,
                )
            } else {
                (
                    "Link system runtime?",
                    "This links your system Firefox installation as the PWAsForFirefox runtime (experimental). It requires a compatible system Firefox in the location expected by firefoxpwa. This may not work in sandboxed environments.",
                    "Link runtime",
                    adw::ResponseAppearance::Suggested,
                )
            };

            let alert = adw::AlertDialog::builder()
                .heading(heading)
                .body_use_markup(false)
                .body(body)
                .build();
            alert.add_response("cancel", "Cancel");
            alert.add_response("confirm", confirm);
            alert.set_response_appearance("confirm", appearance);
            alert.set_default_response(Some("cancel"));
            alert.set_close_response("cancel");

            let dialog = dialog.clone();
            let runtime_row = runtime_row.clone();
            let runtime_link_button = runtime_link_button.clone();
            let reload = Rc::clone(&reload);
            let on_changed = Rc::clone(&on_changed);
            let parent = dialog.clone();
            let linked_runtime = Rc::clone(&linked_runtime);
            alert.choose(Some(&parent), gio::Cancellable::NONE, move |response| {
                if response != "confirm" {
                    return;
                }

                let previous_label = runtime_link_button
                    .label()
                    .map(|label| label.to_string())
                    .unwrap_or_else(|| if is_linked { "Unlink".to_string() } else { "Link".to_string() });
                runtime_link_button.set_sensitive(false);
                runtime_link_button.set_label(if is_linked { "Unlinking" } else { "Linking" });
                runtime_row.set_subtitle(if is_linked { "Removing linked runtime…" } else { "Linking system runtime…" });

                let dialog = dialog.clone();
                let runtime_link_button = runtime_link_button.clone();
                let reload = Rc::clone(&reload);
                let on_changed = Rc::clone(&on_changed);
                let linked_runtime = Rc::clone(&linked_runtime);
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(move || {
                        if is_linked {
                            connector::uninstall_runtime()?;
                            if let Ok(mut cfg) = connector::get_config() {
                                if cfg.get("use_linked_runtime").and_then(|v| v.as_bool()) == Some(true) {
                                    cfg["use_linked_runtime"] = serde_json::Value::Bool(false);
                                    let _ = connector::set_config(cfg);
                                }
                            }
                            Ok::<(), String>(())
                        } else {
                            connector::install_runtime(true)
                        }
                    }).await;
                    match result {
                        Ok(Ok(())) => {
                            linked_runtime.set(!is_linked);
                            dialog.add_toast(adw::Toast::new(if is_linked { "System runtime unlinked" } else { "System runtime linked" }));
                            on_changed();
                        }
                        Ok(Err(e)) => {
                            runtime_link_button.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new(&e));
                        }
                        Err(_) => {
                            runtime_link_button.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new(if is_linked { "Unlinking runtime failed" } else { "Linking runtime failed" }));
                        }
                    }
                    reload();
                });
            });
        }
    });

    Runtime {
        runtime_group,
        options,
        native_row,
        reload,
    }
}
