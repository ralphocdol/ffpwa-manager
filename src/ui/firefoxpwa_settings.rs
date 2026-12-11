use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use adw::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::connector;
use crate::settings::{self, Settings};
use crate::ui::util::first_icon;

static RUNTIME_OPTIONS: [(&str, &str, &str); 4] = [
    ("runtime_enable_wayland", "Use Wayland", "Sets MOZ_ENABLE_WAYLAND for web apps"),
    ("runtime_use_xinput2", "Use XInput 2", "Sets MOZ_USE_XINPUT2 for web apps"),
    ("runtime_use_portals", "Use desktop portals", "Sets GTK_USE_PORTAL for web apps"),
    ("always_patch", "Always patch runtime and profile", "Patch every time a web app launches"),
];

#[derive(Clone, Copy)]
pub enum Page {
    Sources,
    Runtime,
}

fn mark(row: &adw::EntryRow, path: &Path) {
    if path.exists() {
        row.remove_css_class("error");
    } else {
        row.add_css_class("error");
    }
}

fn info_row(title: &str, subtitle: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .use_markup(false)
        .css_classes(["property"])
        .build()
}

fn managed_native_available() -> bool {
    let root = settings::managed_root();
    root.join("bin/firefoxpwa-connector").is_file() && root.join("share/firefoxpwa").is_dir()
}

fn credit_group() -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Powered by PWAsForFirefox")
        .description(
            "Settings and the runtime are managed by the firefoxpwa connector from \
             PWAsForFirefox, an independent project.",
        )
        .build();

    let row = adw::ActionRow::builder()
        .title("PWAsForFirefox")
        .subtitle("filips123/PWAsForFirefox · MPL-2.0")
        .build();
    let source = gtk::Button::builder()
        .label("Source Code")
        .valign(gtk::Align::Center)
        .build();
    source.connect_clicked(|_| {
        let _ = gio::AppInfo::launch_default_for_uri(
            "https://github.com/filips123/PWAsForFirefox",
            None::<&gio::AppLaunchContext>,
        );
    });
    let website = gtk::Button::builder()
        .label("Website")
        .valign(gtk::Align::Center)
        .build();
    website.connect_clicked(|_| {
        let _ = gio::AppInfo::launch_default_for_uri(
            "https://pwasforfirefox.filips.si/",
            None::<&gio::AppLaunchContext>,
        );
    });
    row.add_suffix(&source);
    row.add_suffix(&website);

    group.add(&row);
    group
}

fn path_row(
    title: &str,
    current: &Path,
    default: impl Fn() -> PathBuf + 'static,
    folder: bool,
    on_change: impl Fn(Option<PathBuf>) + 'static,
) -> adw::EntryRow {
    let row = adw::EntryRow::builder()
        .title(title)
        .show_apply_button(true)
        .build();
    row.set_text(&current.to_string_lossy());
    mark(&row, current);

    let browse = gtk::Button::builder()
        .icon_name("document-open-symbolic")
        .tooltip_text("Browse…")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .tooltip_text("Reset to default")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    row.add_suffix(&reset);
    row.add_suffix(&browse);

    let default: Rc<dyn Fn() -> PathBuf> = Rc::new(default);
    // Empty text or the default path means "no override"
    let commit: Rc<dyn Fn(&adw::EntryRow, &str)> = Rc::new({
        let default = Rc::clone(&default);
        move |row, text| {
        let text = text.trim();
        let default = default();
        let is_default = text.is_empty() || Path::new(text) == default;
        if text.is_empty() {
            row.set_text(&default.to_string_lossy());
        }
        mark(row, if is_default { &default } else { Path::new(text) });
        on_change(if is_default { None } else { Some(PathBuf::from(text)) });
    }});

    row.connect_apply({
        let commit = Rc::clone(&commit);
        move |r| commit(r, &r.text())
    });

    reset.connect_clicked({
        let row = row.clone();
        let commit = Rc::clone(&commit);
        move |_| commit(&row, "")
    });

    browse.connect_clicked({
        let row = row.clone();
        let commit = Rc::clone(&commit);
        let title = title.to_string();
        move |btn| {
            let dialog = gtk::FileDialog::builder().title(title.as_str()).build();
            let parent = btn.root().and_downcast::<gtk::Window>();
            let row = row.clone();
            let commit = Rc::clone(&commit);
            let handle = move |result: Result<gio::File, glib::Error>| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        let text = path.to_string_lossy().to_string();
                        row.set_text(&text);
                        commit(&row, &text);
                    }
                }
            };
            if folder {
                dialog.select_folder(parent.as_ref(), gio::Cancellable::NONE, handle);
            } else {
                dialog.open(parent.as_ref(), gio::Cancellable::NONE, handle);
            }
        }
    });

    row
}

fn native_install_row(
    parent: Option<gtk::Window>,
    dialog: &adw::PreferencesDialog,
    reload: Rc<dyn Fn()>,
    on_changed: Rc<dyn Fn()>,
) -> adw::ActionRow {
    let installed = managed_native_available();
    let row = adw::ActionRow::builder()
        .title("Managed binaries (RPM)")
        .subtitle(if installed {
            "Managed FirefoxPWA binaries are installed. You can reinstall/update by selecting another official RPM.\n<a href=\"https://github.com/filips123/PWAsForFirefox\">PWAsForFirefox</a> is licensed under <a href=\"https://github.com/filips123/PWAsForFirefox/blob/main/LICENSE\">MPL-2.0</a>."
        } else {
            "Download the official RPM, then select it here to extract the native program into an app-owned directory.\n<a href=\"https://github.com/filips123/PWAsForFirefox\">PWAsForFirefox</a> is licensed under <a href=\"https://github.com/filips123/PWAsForFirefox/blob/main/LICENSE\">MPL-2.0</a>."
        })
        .use_markup(true)
        .build();

    let download = gtk::Button::builder()
        .label("Get RPM")
        .valign(gtk::Align::Center)
        .tooltip_text("Open the official FirefoxPWA releases page")
        .build();
    download.connect_clicked({
        let dialog = dialog.clone();
        let parent = parent.clone();
        move |_| {
            let dialog = dialog.clone();
            let launcher = gtk::UriLauncher::new(
                "https://github.com/filips123/PWAsForFirefox/releases/latest",
            );
            launcher.launch(
                parent.as_ref(),
                gio::Cancellable::NONE,
                move |result| {
                    if let Err(error) = result {
                        dialog.add_toast(adw::Toast::new(&format!(
                            "Could not open the browser: {error}"
                        )));
                    }
                },
            );
        }
    });

    let install = gtk::Button::builder()
        .label(if installed { "Reinstall / Update" } else { "Select RPM" })
        .valign(gtk::Align::Center)
        .build();

    let buttons = gtk::Box::new(gtk::Orientation::Vertical, 6);
    buttons.set_valign(gtk::Align::Center);
    buttons.append(&download);
    buttons.append(&install);
    row.add_suffix(&buttons);

    install.connect_clicked({
        let dialog = dialog.clone();
        let install = install.clone();
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&on_changed);
        let parent = parent.clone();
        move |_| {
            let filter = gtk::FileFilter::new();
            filter.add_suffix("rpm");
            filter.set_name(Some("RPM packages"));
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);

            let picker = gtk::FileDialog::builder()
                .title("Select the FirefoxPWA RPM")
                .modal(true)
                .build();
            picker.set_filters(Some(&filters));
            picker.set_default_filter(Some(&filter));

            let dialog_for_result = dialog.clone();
            let install_for_result = install.clone();
            let reload = Rc::clone(&reload);
            let on_changed = Rc::clone(&on_changed);
            picker.open(parent.as_ref(), gio::Cancellable::NONE, move |result| {
                let Ok(file) = result else { return };
                let Some(path) = file.path() else {
                    dialog_for_result.add_toast(adw::Toast::new(
                        "The selected file is not available locally.",
                    ));
                    return;
                };

                let previous_label = install_for_result
                    .label()
                    .map(|label| label.to_string())
                    .unwrap_or_else(|| "Select RPM".to_string());

                install_for_result.set_sensitive(false);
                install_for_result.set_label("Installing");

                let dialog = dialog_for_result.clone();
                let install = install_for_result.clone();
                let reload = Rc::clone(&reload);
                let on_changed = Rc::clone(&on_changed);
                glib::spawn_future_local(async move {
                    let result =
                        gio::spawn_blocking(move || crate::native::install_from_rpm(&path)).await;

                    install.set_sensitive(true);
                    match result {
                        Ok(Ok(installed)) => {
                            install.set_label("Reinstall / Update");
                            dialog.add_toast(adw::Toast::new(&format!(
                                "FirefoxPWA Native {} installed.",
                                installed.version
                            )));
                            on_changed();
                        }
                        Ok(Err(error)) => {
                            install.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new(&error));
                        }
                        Err(_) => {
                            install.set_label(&previous_label);
                            dialog.add_toast(adw::Toast::new("Installing FirefoxPWA Native failed"));
                        }
                    }
                    reload();
                });
            });
        }
    });

    row
}

pub fn present(parent: &impl IsA<gtk::Widget>, page: Page, on_changed: impl Fn() + 'static) {
    let on_changed: Rc<dyn Fn()> = Rc::new(on_changed);
    let parent_window = parent.root().and_downcast::<gtk::Window>();
    let current = settings::get();

    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("FirefoxPWA Settings");
    dialog.set_content_width(660);
    dialog.set_content_height(620);

    // Runtime options
    let options = adw::PreferencesGroup::builder()
        .title("Runtime options")
        .description("firefoxpwa's own options. They apply to web apps the next time they are launched.")
        .build();
    let option_rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    let generation = Rc::new(Cell::new(0u32));
    // Filled in after the connector rows are built. reload() then reports
    // whether the configured connector actually works, not just exists.
    let connector_ui: Rc<RefCell<Option<(adw::EntryRow, adw::ActionRow)>>> =
        Rc::new(RefCell::new(None));

    // Versions / runtime
    let native_row = info_row("Version", "Loading…");
    let runtime_row = info_row("Firefox runtime", "Loading…");
    let runtime_open = gtk::Button::builder()
        .icon_name("folder-open-symbolic")
        .valign(gtk::Align::Center)
        .tooltip_text("Open runtime directory")
        .build();
    runtime_open.connect_clicked(|_| {
        let path = settings::get().data_dir().join("runtime");
        let _ = std::fs::create_dir_all(&path);
        let uri = gio::File::for_path(&path).uri();
        let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
    });
    let action_buttons = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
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
    action_buttons.add_widget(&runtime_button);
    action_buttons.add_widget(&runtime_link_button);
    action_buttons.add_widget(&runtime_uninstall_button);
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


    let scope_warning = adw::Banner::builder()
        .title(
            "Directory overrides differ from the environment used outside this app. \
             This app passes these paths to connector commands it starts, but it does not \
             change FFPWA_USERDATA/FFPWA_SYSDATA in your environment or update installed web \
             app launchers. System-launched web apps may use different data.",
        )
        .use_markup(false)
        .revealed(false)
        .build();
    scope_warning.add_css_class("warning");

    // (Re)loads versions and options from the connector
    let reload: Rc<dyn Fn()> = Rc::new({
        let native_row = native_row.clone();
        let runtime_row = runtime_row.clone();
        let runtime_button = runtime_button.clone();
        let runtime_link_button = runtime_link_button.clone();
        let runtime_uninstall_button = runtime_uninstall_button.clone();
        let options = options.clone();
        let option_rows = Rc::clone(&option_rows);
        let generation = Rc::clone(&generation);
        let connector_ui = Rc::clone(&connector_ui);
        let scope_warning = scope_warning.clone();
        let dialog = dialog.clone();
        let linked_runtime = Rc::clone(&linked_runtime);
        move || {
            scope_warning.set_revealed(settings::get().has_dir_env_mismatch());
            let id = generation.get() + 1;
            generation.set(id);

            native_row.set_subtitle("Loading…");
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
                let runtime_row = runtime_row.clone();
                let runtime_button = runtime_button.clone();
                let runtime_link_button = runtime_link_button.clone();
                let runtime_uninstall_button = runtime_uninstall_button.clone();
                let generation = Rc::clone(&generation);
                let connector_ui = Rc::clone(&connector_ui);
                let linked_runtime = Rc::clone(&linked_runtime);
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
                            native_row
                                .set_subtitle(&native.unwrap_or_else(|| "Unknown".to_string()));
                            let installed = runtime.is_some();
                            let is_flatpak = crate::runtime::runtime() == crate::runtime::Runtime::Flatpak;
                            if linked_runtime.get() {
                                runtime_row.set_subtitle("Using linked system runtime");
                                runtime_button.set_visible(false);
                                runtime_uninstall_button.set_visible(false);
                                runtime_link_button.set_label("Unlink");
                                runtime_link_button.set_tooltip_text(Some("Remove the linked system runtime"));
                                runtime_link_button.set_visible(!is_flatpak);
                                runtime_link_button.set_sensitive(!is_flatpak);
                            } else if installed {
                                runtime_row.set_subtitle(&runtime.unwrap_or_else(|| "Installed".to_string()));
                                runtime_button.set_label("Reinstall");
                                runtime_button.set_visible(true);
                                runtime_button.set_sensitive(true);
                                runtime_button.set_tooltip_text(Some("Download and install the Firefox runtime"));
                                runtime_uninstall_button.set_visible(true);
                                runtime_uninstall_button.set_sensitive(true);
                                runtime_link_button.set_visible(false);
                            } else {
                                runtime_row.set_subtitle("Not installed");
                                runtime_button.set_label("Install");
                                runtime_button.set_visible(true);
                                runtime_button.set_sensitive(true);
                                runtime_button.set_tooltip_text(Some("Download and install the Firefox runtime"));
                                runtime_uninstall_button.set_visible(false);
                                runtime_link_button.set_label("Link");
                                runtime_link_button.set_tooltip_text(Some("Link a system Firefox as runtime (experimental)"));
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
                            let is_flatpak = crate::runtime::runtime() == crate::runtime::Runtime::Flatpak;
                            if linked {
                                runtime_row.set_subtitle("Using linked system runtime");
                                runtime_button.set_visible(false);
                                runtime_uninstall_button.set_visible(false);
                                runtime_link_button.set_label("Unlink");
                                runtime_link_button.set_tooltip_text(Some("Remove the linked system runtime"));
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
                                        config.borrow_mut()[key] =
                                            serde_json::Value::Bool(active);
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
                                                Ok(Err(e)) => {
                                                    dialog.add_toast(adw::Toast::new(&e))
                                                }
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
        let dialog = dialog.clone();
        let runtime_row = runtime_row.clone();
        let runtime_button = runtime_button.clone();
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&on_changed);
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
        let dialog = dialog.clone();
        let runtime_row = runtime_row.clone();
        let runtime_uninstall_button = runtime_uninstall_button.clone();
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&on_changed);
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
        let dialog = dialog.clone();
        let runtime_row = runtime_row.clone();
        let runtime_link_button = runtime_link_button.clone();
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&on_changed);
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

    // Bulk maintenance actions, mirroring the PWAsForFirefox extension.
    let actions = adw::PreferencesGroup::builder()
        .title("Actions")
        .description("Maintenance actions provided by the firefoxpwa connector.")
        .build();

    let update_all_row = adw::ActionRow::builder()
        .title("Update all web apps")
        .subtitle("Refresh manifests and icons, then re-register every web app with the system.")
        .build();
    let update_all_button = gtk::Button::builder()
        .label("Update")
        .valign(gtk::Align::Center)
        .build();
    update_all_row.add_suffix(&update_all_button);

    let patch_all_row = adw::ActionRow::builder()
        .title("Patch profiles and runtime")
        .subtitle("Apply the installed firefoxpwa patches to all profiles and the runtime.")
        .build();
    let patch_all_button = gtk::Button::builder()
        .label("Patch")
        .valign(gtk::Align::Center)
        .build();
    patch_all_row.add_suffix(&patch_all_button);
    action_buttons.add_widget(&update_all_button);
    action_buttons.add_widget(&patch_all_button);

    actions.add(&update_all_row);
    actions.add(&patch_all_row);

    update_all_button.connect_clicked({
        let dialog = dialog.clone();
        let button = update_all_button.clone();
        let on_changed = Rc::clone(&on_changed);
        move |_| {
            let manifest_check = gtk::CheckButton::builder()
                .label("Perform manifest updates")
                .active(true)
                .build();
            let alert = adw::AlertDialog::builder()
                .heading("Update all web apps?")
                .body_use_markup(false)
                .body("This downloads and parses manifests for all web apps and registers them with the operating system again. Any manifest changes will also be reflected on your system. Turn off manifest updates to only re-register the existing web apps.")
                .extra_child(&manifest_check)
                .build();
            alert.add_response("cancel", "Cancel");
            alert.add_response("update", "Update");
            alert.set_response_appearance("update", adw::ResponseAppearance::Suggested);
            alert.set_default_response(Some("cancel"));
            alert.set_close_response("cancel");

            let dialog = dialog.clone();
            let button = button.clone();
            let on_changed = Rc::clone(&on_changed);
            let manifest_check = manifest_check.clone();
            let parent = dialog.clone();
            alert.choose(Some(&parent), gio::Cancellable::NONE, move |response| {
                if response != "update" {
                    return;
                }

                let update_manifest = manifest_check.is_active();
                let previous_label = button
                    .label()
                    .map(|label| label.to_string())
                    .unwrap_or_else(|| "Update".to_string());
                button.set_sensitive(false);
                button.set_label("Updating…");

                let dialog = dialog.clone();
                let button = button.clone();
                let on_changed = Rc::clone(&on_changed);
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(move || {
                        connector::update_all_sites(update_manifest, true)
                    })
                    .await;
                    match result {
                        Ok(Ok(())) => {
                            dialog.add_toast(adw::Toast::new("Web apps updated"));
                            on_changed();
                        }
                        Ok(Err(e)) => dialog.add_toast(adw::Toast::new(&e)),
                        Err(_) => dialog.add_toast(adw::Toast::new("Updating web apps failed")),
                    }
                    button.set_label(&previous_label);
                    button.set_sensitive(true);
                });
            });
        }
    });

    patch_all_button.connect_clicked({
        let dialog = dialog.clone();
        let button = patch_all_button.clone();
        move |_| {
            let runtime_check = gtk::CheckButton::builder()
                .label("Patch runtime")
                .active(true)
                .build();
            let profiles_check = gtk::CheckButton::builder()
                .label("Patch profiles")
                .active(true)
                .build();
            let checks = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(6)
                .build();
            checks.append(&runtime_check);
            checks.append(&profiles_check);

            let alert = adw::AlertDialog::builder()
                .heading("Patch profiles and runtime?")
                .body_use_markup(false)
                .body("This patches all profiles and the runtime with the currently installed firefoxpwa version. This is useful after (re)installing a runtime, or if web apps fail to launch.")
                .extra_child(&checks)
                .build();
            alert.add_response("cancel", "Cancel");
            alert.add_response("patch", "Patch");
            alert.set_response_appearance("patch", adw::ResponseAppearance::Suggested);
            alert.set_default_response(Some("cancel"));
            alert.set_close_response("cancel");

            let dialog = dialog.clone();
            let button = button.clone();
            let runtime_check = runtime_check.clone();
            let profiles_check = profiles_check.clone();
            let parent = dialog.clone();
            alert.choose(Some(&parent), gio::Cancellable::NONE, move |response| {
                if response != "patch" {
                    return;
                }

                let patch_runtime = runtime_check.is_active();
                let patch_profiles = profiles_check.is_active();
                let previous_label = button
                    .label()
                    .map(|label| label.to_string())
                    .unwrap_or_else(|| "Patch".to_string());
                button.set_sensitive(false);
                button.set_label("Patching…");

                let dialog = dialog.clone();
                let button = button.clone();
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(move || {
                        connector::patch_all_profiles(patch_runtime, patch_profiles)
                    })
                    .await;
                    match result {
                        Ok(Ok(())) => {
                            dialog.add_toast(adw::Toast::new("Profiles and runtime patched"));
                        }
                        Ok(Err(e)) => dialog.add_toast(adw::Toast::new(&e)),
                        Err(_) => dialog.add_toast(adw::Toast::new("Patching failed")),
                    }
                    button.set_label(&previous_label);
                    button.set_sensitive(true);
                });
            });
        }
    });

    // Locations
    let data_row = path_row(
        "Data directory (FFPWA_USERDATA)",
        &current.data_dir(),
        Settings::default_data_dir,
        true,
        {
            let on_changed = Rc::clone(&on_changed);
            let reload = Rc::clone(&reload);
            move |value| {
                let mut s = settings::get();
                s.data_dir = value;
                settings::set(s);
                on_changed();
                reload();
            }
        },
    );

    let sys_row = path_row(
        "System data directory (FFPWA_SYSDATA)",
        &current.sys_dir(),
        || Settings::default_sys_dir(),
        true,
        {
            let on_changed = Rc::clone(&on_changed);
            let reload = Rc::clone(&reload);
            move |value| {
                let mut s = settings::get();
                s.sys_dir = value;
                settings::set(s);
                on_changed();
                reload();
            }
        },
    );

    // Only shown when the configured connector cannot be started.
    let connector_help = adw::ActionRow::builder()
        .title("Connector not working")
        .subtitle("The configured connector could not be started. Check the path or open the installation instructions for your distribution.")
        .visible(false)
        .build();
    let connector_help_button = gtk::Button::builder()
        .label("Instructions")
        .valign(gtk::Align::Center)
        .build();
    connector_help_button.connect_clicked(|_| {
        let _ = gio::AppInfo::launch_default_for_uri(
            "https://github.com/filips123/PWAsForFirefox/blob/main/native/README.md#installation",
            None::<&gio::AppLaunchContext>,
        );
    });
    connector_help.add_suffix(&connector_help_button);

    let connector_row = path_row(
        "Connector",
        &current.connector_path(),
        || Settings::default_connector(),
        false,
        {
            let on_changed = Rc::clone(&on_changed);
            let reload = Rc::clone(&reload);
            move |value| {
                let mut s = settings::get();
                s.connector = value;
                settings::set(s);
                on_changed();
                reload();
            }
        },
    );

    *connector_ui.borrow_mut() = Some((connector_row.clone(), connector_help.clone()));

    let sources = adw::PreferencesGroup::builder()
        .title("Installation source")
        .description("Where this app gets the firefoxpwa binaries.")
        .build();

    let source_row = adw::ActionRow::builder()
        .title("Binary source")
        .build();
    let update_source_subtitle = {
        let source_row = source_row.clone();
        Rc::new(move |s: &settings::Settings| {
            let text = if s.uses_managed() {
                format!(
                    "Managed: uses binaries extracted by this app into {}.",
                    settings::managed_root().display()
                )
            } else {
                "System: uses the host-installed firefoxpwa.".to_string()
            };
            source_row.set_subtitle(&text);
        })
    };
    update_source_subtitle(&current);
    let source_model = gtk::StringList::new(&["System", "Managed"]);
    let source_dropdown = gtk::DropDown::builder()
        .model(&source_model)
        .valign(gtk::Align::Center)
        .width_request(114)
        .build();
    source_dropdown.set_selected(match current.binary_source {
        settings::BinarySource::System => 0,
        settings::BinarySource::Managed => 1,
    });
    let open_managed = gtk::Button::builder()
        .icon_name("folder-open-symbolic")
        .valign(gtk::Align::Center)
        .tooltip_text("Open managed directory")
        .build();
    open_managed.connect_clicked(|_| {
        let path = settings::managed_root();
        let _ = std::fs::create_dir_all(&path);
        let uri = gio::File::for_path(&path).uri();
        let _ = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
    });
    source_row.add_suffix(&open_managed);
    source_row.add_suffix(&source_dropdown);
    source_row.set_activatable_widget(Some(&source_dropdown));

    let rpm_row = native_install_row(
        parent_window.clone(),
        &dialog,
        Rc::clone(&reload),
        Rc::clone(&on_changed),
    );

    let is_flatpak = crate::runtime::runtime() == crate::runtime::Runtime::Flatpak;
    if is_flatpak {
        source_dropdown.set_selected(1);
    }
    source_dropdown.set_sensitive(!is_flatpak);
    open_managed.set_visible(current.uses_managed());
    rpm_row.set_visible(current.uses_managed());

    source_dropdown.connect_selected_notify({
        let dialog = dialog.clone();
        let data_row = data_row.clone();
        let sys_row = sys_row.clone();
        let connector_row = connector_row.clone();
        let rpm_row = rpm_row.clone();
        let open_managed = open_managed.clone();
        let update_source_subtitle = Rc::clone(&update_source_subtitle);
        let reload = Rc::clone(&reload);
        let on_changed = Rc::clone(&on_changed);
        move |dd| {
            let source = if dd.selected() == 1 {
                settings::BinarySource::Managed
            } else {
                settings::BinarySource::System
            };
            if source == settings::BinarySource::Managed && !is_flatpak && !managed_native_available() {
                // allow selecting, but warn
                dialog.add_toast(adw::Toast::new("Managed binaries are not installed yet. Select an RPM to install them."));
            }
            let mut s = settings::get();
            s.binary_source = source;
            settings::set(s);
            // refresh path row displays to show defaults for the active source
            let s = settings::get();
            if s.data_dir.is_none() { data_row.set_text(&s.data_dir().to_string_lossy()); mark(&data_row, &s.data_dir()); }
            if s.sys_dir.is_none() { sys_row.set_text(&s.sys_dir().to_string_lossy()); mark(&sys_row, &s.sys_dir()); }
            if s.connector.is_none() { connector_row.set_text(&s.connector_path().to_string_lossy()); mark(&connector_row, &s.connector_path()); }
            update_source_subtitle(&s);
            open_managed.set_visible(s.uses_managed());
            rpm_row.set_visible(s.uses_managed());
            on_changed();
            reload();
        }
    });

    sources.add(&source_row);
    sources.add(&rpm_row);
    sources.add(&native_row);

    let locations = adw::PreferencesGroup::builder()
        .title("Installation directories")
        .description("Directories used by the active FirefoxPWA source.")
        .build();
    locations.add(&scope_warning);
    locations.add(&connector_row);
    locations.add(&connector_help);
    locations.add(&data_row);
    locations.add(&sys_row);

    let sources_page = adw::PreferencesPage::builder()
        .title("Sources")
        .icon_name(first_icon(&["folder-symbolic", "folder-open-symbolic"]))
        .build();
    sources_page.add(&sources);
    sources_page.add(&locations);

    let runtime_page = adw::PreferencesPage::builder()
        .title("Runtime")
        .icon_name(first_icon(&[
            "preferences-system-symbolic",
            "applications-system-symbolic",
            "emblem-system-symbolic",
        ]))
        .build();
    runtime_page.add(&runtime_group);
    runtime_page.add(&options);

    let versions_page = adw::PreferencesPage::builder()
        .title("Maintenance")
        .icon_name(first_icon(&[
            "software-update-available-symbolic",
            "system-software-install-symbolic",
            "emblem-synchronizing-symbolic",
        ]))
        .build();
    versions_page.add(&actions);

    let about_page = adw::PreferencesPage::builder()
        .title("About")
        .icon_name(first_icon(&[
            "help-about-symbolic",
            "dialog-information-symbolic",
            "info-symbolic",
        ]))
        .build();
    about_page.add(&credit_group());

    dialog.add(&sources_page);
    dialog.add(&runtime_page);
    dialog.add(&versions_page);
    dialog.add(&about_page);
    dialog.set_visible_page(match page {
        Page::Sources => &sources_page,
        Page::Runtime => &runtime_page,
    });

    reload();
    dialog.present(Some(parent));
}