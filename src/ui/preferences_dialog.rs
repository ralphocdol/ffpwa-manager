use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;

use crate::ui::util::first_icon;
use crate::{launcher, settings, style};

pub fn present(parent: &impl IsA<gtk::Widget>) {
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Preferences");

    // If I ever need more: dialog.add(&behaviour_page());
    dialog.add(&appearance_page());
    if crate::runtime::runtime() != crate::runtime::Runtime::Flatpak {
        dialog.add(&web_apps_page(&dialog));
    }

    dialog.present(Some(parent));
}

fn appearance_page() -> adw::PreferencesPage {
    let current = settings::get().text_scale_percent();

    let adjustment = gtk::Adjustment::new(current as f64, 70.0, 140.0, 5.0, 10.0, 0.0);
    let row = adw::SpinRow::builder()
        .title("Font scale")
        .subtitle("Adjust all text in the app")
        .adjustment(&adjustment)
        .build();

    // Applied and saved as soon as the value changes
    row.connect_value_notify(|row| {
        let percent = row.value().round() as u32;
        let mut s = settings::get();
        s.text_scale = (percent != 100).then_some(percent);
        settings::set(s);
        style::apply_text_scale(percent);
    });

    let reset = gtk::Button::builder()
        .label("Reset")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    reset.connect_clicked({
        let row = row.clone();
        move |_| row.set_value(100.0)
    });

    let group = adw::PreferencesGroup::builder()
        .description("Sandbox AppImage may not inherit the system display scale.")
        .build();
    group.set_header_suffix(Some(&reset));
    group.add(&row);

    let page = adw::PreferencesPage::builder()
        .title("Appearance")
        .icon_name(first_icon(&[
            "preferences-desktop-font_symbolic",
            "applications-font-symbolic",
            "font-x-generic-symbolic",
        ]))
        .height_request(200)
        .build();
    page.add(&group);
    page
}

fn apply_launcher(row: &adw::EntryRow, dialog: &adw::PreferencesDialog) {
    let command = row.text().trim().to_string();
    let mut s = settings::get();
    let value = (!command.is_empty()).then_some(command);
    if s.launch_command == value {
        return;
    }
    s.launch_command = value;
    settings::set(s);

    match launcher::apply_launcher_preference() {
        Ok(()) => dialog.add_toast(adw::Toast::new("Web app launchers updated.")),
        Err(error) => dialog.add_toast(adw::Toast::new(&format!(
            "Could not update web app launchers: {error}"
        ))),
    }
}

fn web_apps_page(dialog: &adw::PreferencesDialog) -> adw::PreferencesPage {
    let row = adw::EntryRow::builder()
        .title("Launcher command")
        .show_apply_button(true)
        .build();
    row.set_text(settings::get().launch_command().unwrap_or(""));
    row.set_tooltip_text(Some(
        "Command placed before `site launch` in every web app's desktop entry.",
    ));

    let reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .tooltip_text("Reset to default")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    row.add_suffix(&reset);

    reset.connect_clicked({
        let row = row.clone();
        let dialog = dialog.clone();
        move |_| {
            row.set_text("");
            apply_launcher(&row, &dialog);
        }
    });

    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        let appimage = appimage.to_string_lossy().into_owned();
        let use_appimage = gtk::Button::builder()
            .label("Use this AppImage")
            .valign(gtk::Align::Center)
            .tooltip_text("Insert this AppImage path as the launcher command")
            .build();
        use_appimage.connect_clicked({
            let row = row.clone();
            let dialog = dialog.clone();
            move |_| {
                row.set_text(&launcher::exec_quote(&appimage));
                apply_launcher(&row, &dialog);
            }
        });
        row.add_suffix(&use_appimage);
    }

    row.connect_apply({
        let dialog = dialog.clone();
        move |row| apply_launcher(row, &dialog)
    });

    let sandbox_id_row = adw::EntryRow::builder()
        .title("Sandbox app ID")
        .show_apply_button(true)
        .build();
    sandbox_id_row.set_text(settings::get().sandbox_app_id().unwrap_or(""));
    sandbox_id_row.set_tooltip_text(Some(
        "Wayland app ID enforced by the sandbox. Leave empty to use this app's ID.",
    ));
    sandbox_id_row.connect_apply({
        let dialog = dialog.clone();
        move |row| {
            let value = row.text().trim().to_string();
            let mut s = settings::get();
            s.sandbox_app_id = (!value.is_empty()).then_some(value);
            settings::set(s);
            match launcher::apply_launcher_preference() {
                Ok(()) => dialog.add_toast(adw::Toast::new("Web app window identity updated.")),
                Err(error) => dialog.add_toast(adw::Toast::new(&format!(
                    "Could not update web app window identity: {error}"
                ))),
            }
        }
    });

    let group = adw::PreferencesGroup::builder()
        .title("Web app launchers")
        .description(
            "Command placed before `site launch` in every web app's desktop entry. \
             Leave empty to use the default firefoxpwa launcher. Paths with spaces \
             must use double quotes.",
        )
        .build();
    group.add(&row);
    group.add(&sandbox_id_row);

    let page = adw::PreferencesPage::builder()
        .title("Web Apps")
        .icon_name(first_icon(&[
            "web-browser-symbolic",
            "applications-internet-symbolic",
            "network-workgroup-symbolic",
        ]))
        .build();
    page.add(&group);
    page
}
