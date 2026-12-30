use super::Shared;
use super::runtime::Runtime;
use super::{managed_native_available, mark};
use crate::settings;
use crate::settings::Settings;
use adw::gtk;
use adw::prelude::*;
use adw::{gio, glib};
use libadwaita as adw;
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
    #[rustfmt::skip]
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
            launcher.launch(parent.as_ref(), gio::Cancellable::NONE, move |result| {
                if let Err(error) = result {
                    dialog.add_toast(adw::Toast::new(&format!(
                        "Could not open the browser: {error}"
                    )));
                }
            });
        }
    });

    #[rustfmt::skip]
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
                            dialog
                                .add_toast(adw::Toast::new("Installing FirefoxPWA Native failed"));
                        }
                    }
                    reload();
                });
            });
        }
    });

    row
}
pub(super) struct Sources {
    pub sources: adw::PreferencesGroup,
    pub locations: adw::PreferencesGroup,
}

pub(super) fn build(shared: &Shared, runtime: &Runtime) -> Sources {
    let dialog = shared.dialog.clone();
    let on_changed = Rc::clone(&shared.on_changed);
    let reload = runtime.reload.clone();
    let parent_window = shared.parent_window.clone();
    let current = shared.current.clone();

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

    *shared.connector_ui.borrow_mut() = Some((connector_row.clone(), connector_help.clone()));

    let sources = adw::PreferencesGroup::builder()
        .title("Installation source")
        .description("Where this app gets the firefoxpwa binaries.")
        .build();

    let source_row = adw::ActionRow::builder().title("Binary source").build();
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

    let launch_ui = Rc::clone(&shared.launch_ui);
    let update_all_action_row = Rc::clone(&shared.update_all_action_row);
    source_dropdown.connect_selected_notify({
        let dialog = dialog.clone();
        let launch_ui = Rc::clone(&launch_ui);
        let update_all_action_row = Rc::clone(&update_all_action_row);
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
            if source == settings::BinarySource::Managed
                && !is_flatpak
                && !managed_native_available()
            {
                // allow selecting, but warn
                dialog.add_toast(adw::Toast::new(
                    "Managed binaries are not installed yet. Select an RPM to install them.",
                ));
            }
            let mut s = settings::get();
            s.binary_source = source;
            settings::set(s);
            // refresh path row displays to show defaults for the active source
            let s = settings::get();
            if s.data_dir.is_none() {
                data_row.set_text(&s.data_dir().to_string_lossy());
                mark(&data_row, &s.data_dir());
            }
            if s.sys_dir.is_none() {
                sys_row.set_text(&s.sys_dir().to_string_lossy());
                mark(&sys_row, &s.sys_dir());
            }
            if s.connector.is_none() {
                connector_row.set_text(&s.connector_path().to_string_lossy());
                mark(&connector_row, &s.connector_path());
            }
            update_source_subtitle(&s);
            open_managed.set_visible(s.uses_managed());
            rpm_row.set_visible(s.uses_managed());
            let visible = super::launch::launch_options_visible();
            if let Some(group) = launch_ui.borrow().as_ref() {
                group.set_visible(visible);
            }
            if let Some(row) = update_all_action_row.borrow().as_ref() {
                row.set_visible(!visible);
            }
            on_changed();
            reload();
        }
    });

    sources.add(&source_row);
    sources.add(&rpm_row);
    sources.add(&runtime.native_row);

    let locations = adw::PreferencesGroup::builder()
        .title("Installation directories")
        .description("Directories used by the active FirefoxPWA source.")
        .build();
    locations.add(&shared.scope_warning);
    locations.add(&connector_row);
    locations.add(&connector_help);
    locations.add(&data_row);
    locations.add(&sys_row);
    Sources { sources, locations }
}
