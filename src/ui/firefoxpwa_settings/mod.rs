mod about;
mod maintenance;
mod runtime;
mod sources;

pub use maintenance::confirm_update_all_sites;

use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::settings;
use crate::ui::util::first_icon;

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

/// State shared between the runtime and sources page builders.
pub(super) struct Shared {
    pub dialog: adw::PreferencesDialog,
    pub on_changed: Rc<dyn Fn()>,
    pub current: settings::Settings,
    pub action_buttons: gtk::SizeGroup,
    pub scope_warning: adw::Banner,
    pub connector_ui: Rc<RefCell<Option<(adw::EntryRow, adw::ActionRow)>>>,
    pub parent_window: Option<gtk::Window>,
}

pub fn present(parent: &impl IsA<gtk::Widget>, page: Page, on_changed: impl Fn() + 'static) {
    let on_changed: Rc<dyn Fn()> = Rc::new(on_changed);
    let parent_window = parent.root().and_downcast::<gtk::Window>();
    let current = settings::get();

    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("FirefoxPWA Settings");
    dialog.set_content_width(660);
    dialog.set_content_height(620);

    // Scope warning, shown as part of the locations group.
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

    let action_buttons = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);

    // Filled in after the connector rows are built. reload() then reports
    // whether the configured connector actually works, not just exists.
    let connector_ui: Rc<RefCell<Option<(adw::EntryRow, adw::ActionRow)>>> =
        Rc::new(RefCell::new(None));

    let shared = Shared {
        dialog: dialog.clone(),
        on_changed,
        current,
        action_buttons,
        scope_warning,
        connector_ui,
        parent_window,
    };

    let runtime = runtime::build(&shared);
    let sources = sources::build(&shared, &runtime);
    let maintenance = maintenance::build(&shared);
    let about = about::build();

    // Sources page: the "Installation source" group and the "Installation directories" group
    let sources_page = adw::PreferencesPage::builder()
        .title("Sources")
        .icon_name(first_icon(&["folder-symbolic", "folder-open-symbolic"]))
        .build();
    sources_page.add(&sources.sources);
    sources_page.add(&sources.locations);

    // Runtime page: the "Firefox runtime" group and the "Runtime options" group
    let runtime_page = adw::PreferencesPage::builder()
        .title("Runtime")
        .icon_name(first_icon(&[
            "preferences-system-symbolic",
            "applications-system-symbolic",
            "emblem-system-symbolic",
        ]))
        .build();
    runtime_page.add(&runtime.runtime_group);
    runtime_page.add(&runtime.options);

    // Maintenance page: the "Actions" group
    let versions_page = adw::PreferencesPage::builder()
        .title("Maintenance")
        .icon_name(first_icon(&[
            "software-update-available-symbolic",
            "system-software-install-symbolic",
            "emblem-synchronizing-symbolic",
        ]))
        .build();
    versions_page.add(&maintenance);

    // About page: the credit group
    let about_page = adw::PreferencesPage::builder()
        .title("About")
        .icon_name(first_icon(&[
            "help-about-symbolic",
            "dialog-information-symbolic",
            "info-symbolic",
        ]))
        .build();
    about_page.add(&about);

    dialog.add(&sources_page);
    dialog.add(&runtime_page);
    dialog.add(&versions_page);
    dialog.add(&about_page);
    dialog.set_visible_page(match page {
        Page::Sources => &sources_page,
        Page::Runtime => &runtime_page,
    });

    let reload = runtime.reload.clone();
    reload();
    dialog.present(Some(parent));
}
