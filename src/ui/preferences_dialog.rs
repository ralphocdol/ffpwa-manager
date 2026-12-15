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

fn compose_sandbox_launcher_command(executable: &str, id: &str) -> Option<String> {
    let executable = executable.trim();
    let id = id.trim();
    if executable.is_empty() || id.is_empty() {
        return None;
    }
    let target_arg = crate::launcher::exec_quote(&format!("--target={executable}"));
    Some(format!("{executable} sandbox-run --id={id} {target_arg} --"))
}

fn web_apps_page(dialog: &adw::PreferencesDialog) -> adw::PreferencesPage {
    let row = adw::EntryRow::builder()
        .title("Launcher command")
        .show_apply_button(true)
        .build();
    let row_text = settings::get()
        .launch_command()
        .map(|command| command.to_string())
        .filter(|command| !command.trim().is_empty())
        .unwrap_or_else(|| {
            std::env::var_os("APPIMAGE")
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
    row.set_text(&row_text);
    row.set_tooltip_text(Some(
        "Command placed before `site launch` in every web app's desktop entry.",
    ));

    let reset = gtk::Button::builder()
        .label("Reset")
        .valign(gtk::Align::Center)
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

    let sandbox_preset = adw::ComboRow::builder()
        .title("Preset")
        .subtitle("Only needed when a sandbox forces one shared app ID")
        .model(&gtk::StringList::new(&[
            "None",
            "AppManager (kem-a/AppManager)",
            "Custom",
        ]))
        .build();
    let sandbox_value = adw::EntryRow::builder()
        .title("App name in AppManager")
        .show_apply_button(true)
        .build();
    let sandbox_exec = adw::EntryRow::builder()
        .title("Executable")
        .show_apply_button(true)
        .build();
    let sandbox_run_id = adw::EntryRow::builder()
        .title("Sandbox run ID")
        .show_apply_button(true)
        .build();

    let preset_index = match settings::get().sandbox_preset() {
        "appmanager" => 1u32,
        "custom" => 2u32,
        _ => 0u32,
    };
    sandbox_preset.set_selected(preset_index);
    row.set_visible(preset_index != 1);
    update_sandbox_value_row(&sandbox_value, preset_index, &sandbox_exec, &sandbox_run_id);
    sandbox_value.set_text(settings::get().sandbox_app_id().unwrap_or(""));

    fn update_sandbox_value_row(
        row: &adw::EntryRow,
        preset: u32,
        exec: &adw::EntryRow,
        id_row: &adw::EntryRow,
    ) {
        match preset {
            1 => {
                row.set_title("App ID");
                row.set_tooltip_text(Some("The app ID enforced by the sandbox."));
                row.set_visible(true);
                row.set_show_apply_button(false);
                row.set_editable(false);
                exec.set_visible(true);
                id_row.set_visible(true);
            }
            2 => {
                row.set_title("Custom");
                row.set_tooltip_text(Some("The app ID enforced by the sandbox."));
                row.set_visible(true);
                row.set_show_apply_button(true);
                row.set_editable(true);
                exec.set_visible(false);
                id_row.set_visible(false);
            }
            _ => {
                row.set_visible(true);
                exec.set_visible(false);
                id_row.set_visible(false);
            }
        }
    }

    fn sync_sandbox_launcher_command(
        row: &adw::EntryRow,
        exec: &adw::EntryRow,
        id_row: &adw::EntryRow,
        dialog: &adw::PreferencesDialog,
    ) {
        let composed = compose_sandbox_launcher_command(exec.text().trim(), id_row.text().trim());
        let current = row.text().trim().to_string();
        if composed.as_deref() != Some(current.as_str()) {
            if let Some(cmd) = composed {
                row.set_text(&cmd);
                apply_launcher(row, dialog);
            }
        }
    }

    fn apply_sandbox(_dialog: &adw::PreferencesDialog, preset: u32, value: String) {
        let mut s = settings::get();
        s.sandbox_preset = Some(match preset {
            1 => "appmanager".to_string(),
            2 => "custom".to_string(),
            _ => "none".to_string(),
        });
        s.sandbox_app_id = (!value.is_empty()).then_some(value);
        settings::set(s);
    }

    sandbox_preset.connect_selected_notify({
        let dialog = dialog.clone();
        let sandbox_value = sandbox_value.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let row = row.clone();
        move |row2| {
            let preset = row2.selected();
            update_sandbox_value_row(&sandbox_value, preset, &sandbox_exec, &sandbox_run_id);
            row.set_visible(preset != 1);
            if preset == 1 {
                sync_sandbox_launcher_command(&row, &sandbox_exec, &sandbox_run_id, &dialog);
            }
            apply_sandbox(&dialog, preset, sandbox_value.text().trim().to_string());
        }
    });
    sandbox_value.connect_apply({
        let dialog = dialog.clone();
        let sandbox_preset = sandbox_preset.clone();
        let sandbox_value = sandbox_value.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let row = row.clone();
        move |row2| {
            let preset = sandbox_preset.selected();
            update_sandbox_value_row(&sandbox_value, preset, &sandbox_exec, &sandbox_run_id);
            row.set_visible(preset != 1);
            if preset == 1 {
                sync_sandbox_launcher_command(&row, &sandbox_exec, &sandbox_run_id, &dialog);
            }
            apply_sandbox(&dialog, preset, row2.text().trim().to_string());
        }
    });
    sandbox_exec.connect_apply({
        let dialog = dialog.clone();
        let row = row.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        move |_| {
            sync_sandbox_launcher_command(&row, &sandbox_exec, &sandbox_run_id, &dialog);
        }
    });
    sandbox_run_id.connect_apply({
        let dialog = dialog.clone();
        let row = row.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        move |_| {
            sync_sandbox_launcher_command(&row, &sandbox_exec, &sandbox_run_id, &dialog);
        }
    });

    let apply_row = adw::ActionRow::builder()
        .title("Apply to web apps")
        .subtitle("Open the same update used by FirefoxPWA Settings to re-register web apps.")
        .build();
    let apply_button = gtk::Button::builder()
        .label("Apply")
        .valign(gtk::Align::Center)
        .build();
    apply_row.add_suffix(&apply_button);
    apply_row.set_activatable_widget(Some(&apply_button));
    apply_button.connect_clicked({
        let dialog = dialog.clone();
        move |button| {
            crate::ui::firefoxpwa_settings::confirm_update_all_sites(&dialog, button, None);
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
    group.add(&sandbox_preset);
    group.add(&sandbox_value);
    group.add(&row);
    group.add(&sandbox_exec);
    group.add(&sandbox_run_id);
    group.add(&apply_row);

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