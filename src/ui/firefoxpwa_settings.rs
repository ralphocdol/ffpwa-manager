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

static RUNTIME_OPTIONS: [(&str, &str, &str); 5] = [
    ("runtime_enable_wayland", "Use Wayland", "Sets MOZ_ENABLE_WAYLAND for web apps"),
    ("runtime_use_xinput2", "Use XInput 2", "Sets MOZ_USE_XINPUT2 for web apps"),
    ("runtime_use_portals", "Use desktop portals", "Sets GTK_USE_PORTAL for web apps"),
    ("always_patch", "Always patch runtime and profile", "Patch every time a web app launches"),
    ("use_linked_runtime", "Use linked runtime (experimental)", "Use the system runtime to save disk space"),
];

#[derive(Clone, Copy)]
pub enum Page {
    Runtime,
    Directories,
    Versions,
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
    let open = gtk::Button::builder()
        .label("Open")
        .valign(gtk::Align::Center)
        .build();
    open.connect_clicked(|_| {
        let _ = gio::AppInfo::launch_default_for_uri(
            "https://github.com/filips123/PWAsForFirefox",
            None::<&gio::AppLaunchContext>,
        );
    });
    row.add_suffix(&open);

    group.add(&row);
    group
}

fn path_row(
    title: &str,
    current: &Path,
    default: PathBuf,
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

    // Empty text or the default path means "no override"
    let commit: Rc<dyn Fn(&adw::EntryRow, &str)> = Rc::new(move |row, text| {
        let text = text.trim();
        let is_default = text.is_empty() || Path::new(text) == default;
        if text.is_empty() {
            row.set_text(&default.to_string_lossy());
        }
        mark(row, if is_default { &default } else { Path::new(text) });
        on_change(if is_default { None } else { Some(PathBuf::from(text)) });
    });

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

#[cfg(feature = "flatpak")]
fn native_install_row(
    parent: Option<gtk::Window>,
    dialog: &adw::PreferencesDialog,
    reload: Rc<dyn Fn()>,
    on_changed: Rc<dyn Fn()>,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title("Download the RPM package")
        .subtitle("Download the RPM package from the official releases page, then pick it here to extract it. <a href=\"https://github.com/filips123/PWAsForFirefox\">PWAsForFirefox</a> is licensed under <a href=\"https://github.com/filips123/PWAsForFirefox/blob/main/LICENSE\">MPL-2.0</a>.")
        .use_markup(true)
        .build();

    let download = gtk::Button::builder()
        .label("Download…")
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
        .label("Select RPM…")
        .valign(gtk::Align::Center)
        .build();

    row.add_suffix(&download);
    row.add_suffix(&install);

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
                    .unwrap_or_else(|| "Select RPM…".to_string());

                install_for_result.set_sensitive(false);
                install_for_result.set_label("Installing…");

                let dialog = dialog_for_result.clone();
                let install = install_for_result.clone();
                let reload = Rc::clone(&reload);
                let on_changed = Rc::clone(&on_changed);
                glib::spawn_future_local(async move {
                    let result =
                        gio::spawn_blocking(move || crate::native::install_from_rpm(&path)).await;

                    install.set_sensitive(true);
                    install.set_label(&previous_label);
                    match result {
                        Ok(Ok(installed)) => {
                            dialog.add_toast(adw::Toast::new(&format!(
                                "FirefoxPWA Native {} installed.",
                                installed.version
                            )));
                            on_changed();
                        }
                        Ok(Err(error)) => {
                            dialog.add_toast(adw::Toast::new(&error));
                        }
                        Err(_) => {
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
    #[cfg(feature = "flatpak")]
    let parent_window = parent.root().and_downcast::<gtk::Window>();
    let current = settings::get();

    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("FirefoxPWA Settings");
    dialog.set_content_width(640);
    dialog.set_content_height(460);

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

    // Versions
    let native_row = info_row("Native program", "Loading…");
    let runtime_row = info_row("Firefox runtime", "Loading…");
    let runtime_button = gtk::Button::builder()
        .label("Install…")
        .valign(gtk::Align::Center)
        .tooltip_text("Download and install the Firefox runtime")
        .build();
    runtime_row.add_suffix(&runtime_button);
    let versions = adw::PreferencesGroup::builder().title("Versions").build();
    versions.add(&native_row);
    versions.add(&runtime_row);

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
        let options = options.clone();
        let option_rows = Rc::clone(&option_rows);
        let generation = Rc::clone(&generation);
        let connector_ui = Rc::clone(&connector_ui);
        let scope_warning = scope_warning.clone();
        let dialog = dialog.clone();
        move || {
            scope_warning.set_revealed(settings::get().has_dir_env_mismatch());
            let id = generation.get() + 1;
            generation.set(id);

            native_row.set_subtitle("Loading…");
            runtime_row.set_subtitle("Loading…");
            runtime_button.set_sensitive(false);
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
                let generation = Rc::clone(&generation);
                let connector_ui = Rc::clone(&connector_ui);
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
                            runtime_row.set_subtitle(
                                &runtime.unwrap_or_else(|| "Not installed".to_string()),
                            );
                            runtime_button.set_label(if installed {
                                "Reinstall…"
                            } else {
                                "Install…"
                            });
                            runtime_button.set_sensitive(true);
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
                                if key == "use_linked_runtime" {
                                    let warning = gtk::Image::from_icon_name("dialog-warning-symbolic");
                                    warning.set_valign(gtk::Align::Center);
                                    warning.set_tooltip_text(Some("Experimental. Requires additional configuration; enabling this alone has no effect. Read the source documentation."));

                                    row.add_prefix(&warning);
                                }
                                row.set_active(value);
                                row.connect_active_notify({
                                    let config = Rc::clone(&config);
                                    let options = options.clone();
                                    let dialog = dialog.clone();
                                    move |r| {
                                        config.borrow_mut()[key] =
                                            serde_json::Value::Bool(r.is_active());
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
                    .unwrap_or_else(|| "Install…".to_string());
                runtime_button.set_sensitive(false);
                runtime_button.set_label("Installing…");
                runtime_row.set_subtitle("Installing… This can take several minutes.");

                let dialog = dialog.clone();
                let runtime_button = runtime_button.clone();
                let reload = Rc::clone(&reload);
                let on_changed = Rc::clone(&on_changed);
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(connector::install_runtime).await;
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

    // Locations
    let data_row = path_row(
        "Data directory (FFPWA_USERDATA)",
        &current.data_dir(),
        Settings::default_data_dir(),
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
        Settings::default_sys_dir(),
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
        Settings::default_connector(),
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

    let locations = adw::PreferencesGroup::builder()
        .title("Installation Directories")
        .description("The directories where firefoxpwa installs and keeps its data.")
        .build();
    locations.add(&scope_warning);
    locations.add(&data_row);
    locations.add(&sys_row);
    locations.add(&connector_row);
    #[cfg(not(feature = "flatpak"))]
    locations.add(&connector_help);
    #[cfg(feature = "flatpak")]
    locations.add(&native_install_row(
        parent_window,
        &dialog,
        Rc::clone(&reload),
        Rc::clone(&on_changed),
    ));

    let locations_page = adw::PreferencesPage::builder()
        .title("Directories")
        .icon_name(first_icon(&["folder-symbolic", "folder-open-symbolic"]))
        .build();
    locations_page.add(&locations);

    let runtime_page = adw::PreferencesPage::builder()
        .title("Runtime")
        .icon_name(first_icon(&[
            "preferences-system-symbolic",
            "applications-system-symbolic",
            "emblem-system-symbolic",
        ]))
        .build();
    runtime_page.add(&options);

    let versions_page = adw::PreferencesPage::builder()
        .title("Versions")
        .icon_name(first_icon(&[
            "dialog-information-symbolic",
            "help-about-symbolic",
            "info-symbolic",
        ]))
        .build();
    versions_page.add(&versions);
    versions_page.add(&credit_group());

    dialog.add(&runtime_page);
    dialog.add(&locations_page);
    dialog.add(&versions_page);
    dialog.set_visible_page(match page {
        Page::Runtime => &runtime_page,
        Page::Directories => &locations_page,
        Page::Versions => &versions_page,
    });

    reload();
    dialog.present(Some(parent));
}