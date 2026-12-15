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

fn compose_sandbox_launcher_command(
    executable: &str,
    id: &str,
    target: &str,
) -> Option<String> {
    let executable = executable.trim();
    let id = id.trim();
    let target = target.trim();
    if executable.is_empty() || id.is_empty() || target.is_empty() {
        return None;
    }
    let target_arg = crate::launcher::exec_quote(&format!("--target={target}"));
    Some(format!("{executable} sandbox-run --id={id} {target_arg} --"))
}

fn web_apps_page(dialog: &adw::PreferencesDialog) -> adw::PreferencesPage {
    // Launcher command row (read-only display).
    let row = adw::EntryRow::builder()
        .title("Launcher command")
        .build();
    let default_text = std::env::var_os("APPIMAGE")
        .map(|path| launcher::exec_quote(&path.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let s0 = settings::get();
    let preset_name = s0.selected_preset();
    let row_text = s0
        .launcher_command(preset_name)
        .map(|command| command.to_string())
        .filter(|command| !command.trim().is_empty())
        .unwrap_or_else(|| default_text.clone());
    row.set_text(&row_text);
    row.set_editable(false);
    row.set_tooltip_text(Some(
        "Command placed before `site launch` in every web app's desktop entry.",
    ));

    let reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .valign(gtk::Align::Center)
        .build();
    row.add_suffix(&reset);
    let reset_button = reset.clone();

    reset.connect_clicked({
        let row = row.clone();
        let default_text_reset = default_text.clone();
        move |_| {
            row.set_text(&default_text_reset);
        }
    });

    {
        let reset_button = reset_button.clone();
        let default_text = default_text.clone();
        let row2 = row.clone();
        reset_button.set_sensitive(row.text().trim() != default_text.as_str());
        row.connect_changed(move |_| {
            reset_button.set_sensitive(row2.text().trim() != default_text.as_str());
        });
    }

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
    let app_id_reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .valign(gtk::Align::Center)
        .build();
    sandbox_value.add_suffix(&app_id_reset);
    app_id_reset.connect_clicked({
        let sandbox_value = sandbox_value.clone();
        move |_| {
            sandbox_value.set_text("io.appmanager.sandboxed.FFPWA_Manager");
        }
    });
    {
        let app_id_reset = app_id_reset.clone();
        let sandbox_value2 = sandbox_value.clone();
        let default_id = "io.appmanager.sandboxed.FFPWA_Manager".to_string();
        app_id_reset.set_sensitive(sandbox_value.text().trim() != default_id.as_str());
        sandbox_value.connect_changed(move |_| {
            app_id_reset.set_sensitive(sandbox_value2.text().trim() != default_id.as_str());
        });
    }
    let sandbox_exec = adw::EntryRow::builder()
        .title("Executable")
        .show_apply_button(true)
        .build();
    let sandbox_run_id = adw::EntryRow::builder()
        .title("Sandbox ID")
        .show_apply_button(true)
        .build();
    let sandbox_target = adw::EntryRow::builder()
        .title("Target")
        .show_apply_button(true)
        .build();

    let preset_index = match preset_name {
        "appmanager" => 1u32,
        "custom" => 2u32,
        _ => 0u32,
    };
    sandbox_preset.set_selected(preset_index);
    let entry = match preset_name {
        "appmanager" => &s0.launcher.appmanager,
        "custom" => &s0.launcher.custom,
        _ => &s0.launcher.none,
    };
    sandbox_value.set_text(entry.app_id.as_deref().unwrap_or(""));
    sandbox_exec.set_text(s0.launcher.appmanager.exec.as_deref().unwrap_or(""));
    sandbox_run_id.set_text(s0.launcher.appmanager.run_id.as_deref().unwrap_or(""));
    sandbox_target.set_text(s0.launcher.appmanager.target.as_deref().unwrap_or(""));
    update_sandbox_value_row(&sandbox_value, preset_index, &sandbox_exec, &sandbox_run_id, &sandbox_target, &row, &reset_button, &app_id_reset);
    refresh_launcher_command(&row, preset_index, &sandbox_exec, &sandbox_run_id, &sandbox_target);

    fn update_sandbox_value_row(
        row: &adw::EntryRow,
        preset: u32,
        exec: &adw::EntryRow,
        id_row: &adw::EntryRow,
        target_row: &adw::EntryRow,
        launcher_row: &adw::EntryRow,
        reset_button: &gtk::Button,
        app_id_reset: &gtk::Button,
    ) {
        match preset {
            1 => {
                row.set_title("App ID");
                row.set_tooltip_text(Some("The app ID enforced by the sandbox."));
                row.set_visible(true);
                row.set_show_apply_button(true);
                row.set_editable(true);
                exec.set_visible(true);
                id_row.set_visible(true);
                target_row.set_visible(true);
                launcher_row.set_editable(false);
                launcher_row.set_show_apply_button(false);
                reset_button.set_visible(false);
                app_id_reset.set_visible(true);
            }
            2 => {
                row.set_title("App ID");
                row.set_tooltip_text(Some("The app ID enforced by the sandbox."));
                row.set_visible(true);
                row.set_show_apply_button(true);
                row.set_editable(true);
                exec.set_visible(false);
                id_row.set_visible(false);
                target_row.set_visible(false);
                launcher_row.set_editable(true);
                launcher_row.set_show_apply_button(true);
                reset_button.set_visible(true);
                app_id_reset.set_visible(false);
            }
            _ => {
                row.set_visible(false);
                exec.set_visible(false);
                id_row.set_visible(false);
                target_row.set_visible(false);
                launcher_row.set_editable(true);
                launcher_row.set_show_apply_button(true);
                reset_button.set_visible(true);
                app_id_reset.set_visible(false);
            }
        }
    }

    fn refresh_launcher_command(
        row: &adw::EntryRow,
        preset: u32,
        exec: &adw::EntryRow,
        id_row: &adw::EntryRow,
        target_row: &adw::EntryRow,
    ) {
        if preset != 1 {
            return;
        }
        let Some(cmd) = compose_sandbox_launcher_command(
            exec.text().trim(),
            id_row.text().trim(),
            target_row.text().trim(),
        ) else {
            return;
        };
        if row.text().trim() != cmd {
            row.set_text(&cmd);
        }
        let mut s = settings::get();
        if s.launcher.appmanager.launcher_command.as_deref() != Some(cmd.as_str()) {
            s.launcher.appmanager.launcher_command = Some(cmd);
            settings::set(s);
        }
    }

    fn save_sandbox_inputs(exec: &adw::EntryRow, id_row: &adw::EntryRow, target_row: &adw::EntryRow) {
        let mut s = settings::get();
        let entry = &mut s.launcher.appmanager;
        if !exec.text().trim().is_empty() {
            entry.exec = Some(exec.text().trim().to_string());
        }
        if !id_row.text().trim().is_empty() {
            entry.run_id = Some(id_row.text().trim().to_string());
        }
        if !target_row.text().trim().is_empty() {
            entry.target = Some(target_row.text().trim().to_string());
        }
        settings::set(s);
    }

    fn apply_sandbox(_dialog: &adw::PreferencesDialog, preset: u32, value: String) {
        let mut s = settings::get();
        let name = match preset {
            1 => "appmanager",
            2 => "custom",
            _ => "none",
        };
        s.launcher.none.selected = name == "none";
        s.launcher.appmanager.selected = name == "appmanager";
        s.launcher.custom.selected = name == "custom";
        let entry = match name {
            "none" => &mut s.launcher.none,
            "appmanager" => &mut s.launcher.appmanager,
            _ => &mut s.launcher.custom,
        };
        if name == "appmanager" {
            if !value.is_empty() {
                entry.app_id = Some(value);
            } else if entry.app_id.as_deref().unwrap_or("").is_empty() {
                entry.app_id = Some("io.appmanager.sandboxed.FFPWA_Manager".to_string());
            }
        } else if name == "custom" {
            entry.app_id = (!value.is_empty()).then_some(value);
        }
        settings::set(s);
    }

    sandbox_preset.connect_selected_notify({
        let dialog = dialog.clone();
        let sandbox_value = sandbox_value.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        let row = row.clone();
        let reset_button = reset_button.clone();
        let app_id_reset = app_id_reset.clone();
        let row_text_reset = row_text.clone();
        move |row2| {
            let preset = row2.selected();
            let name = match preset { 1 => "appmanager", 2 => "custom", _ => "none" };
            let s = settings::get();
            let entry = match name {
                "appmanager" => &s.launcher.appmanager,
                "custom" => &s.launcher.custom,
                _ => &s.launcher.none,
            };
            update_sandbox_value_row(&sandbox_value, preset, &sandbox_exec, &sandbox_run_id, &sandbox_target, &row, &reset_button, &app_id_reset);
            sandbox_value.set_text(entry.app_id.as_deref().unwrap_or(""));
            if preset != 1 {
                let cmd = s.launcher_command(name)
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| row_text_reset.clone());
                row.set_text(&cmd);
            }
            refresh_launcher_command(&row, preset, &sandbox_exec, &sandbox_run_id, &sandbox_target);
            apply_sandbox(&dialog, preset, sandbox_value.text().trim().to_string());
        }
    });
    sandbox_value.connect_apply({
        let dialog = dialog.clone();
        let sandbox_preset = sandbox_preset.clone();
        let sandbox_value = sandbox_value.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        let row = row.clone();
        let reset_button = reset_button.clone();
        let app_id_reset = app_id_reset.clone();
        let row_text_reset = row_text.clone();
        move |row2| {
            let preset = sandbox_preset.selected();
            update_sandbox_value_row(&sandbox_value, preset, &sandbox_exec, &sandbox_run_id, &sandbox_target, &row, &reset_button, &app_id_reset);
            if preset != 1 {
                let name = match preset { 2 => "custom", _ => "none" };
                let s = settings::get();
                let cmd = s.launcher_command(name)
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| row_text_reset.clone());
                row.set_text(&cmd);
            }
            refresh_launcher_command(&row, preset, &sandbox_exec, &sandbox_run_id, &sandbox_target);
            apply_sandbox(&dialog, preset, row2.text().trim().to_string());
        }
    });
    sandbox_exec.connect_apply({
        let row = row.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        move |_| {
            let exec = sandbox_exec.clone();
            let id_row = sandbox_run_id.clone();
            let target_row = sandbox_target.clone();
            save_sandbox_inputs(&exec, &id_row, &target_row);
            refresh_launcher_command(&row, 1, &exec, &id_row, &target_row);
        }
    });
    sandbox_run_id.connect_apply({
        let row = row.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        move |_| {
            let exec = sandbox_exec.clone();
            let id_row = sandbox_run_id.clone();
            let target_row = sandbox_target.clone();
            save_sandbox_inputs(&exec, &id_row, &target_row);
            refresh_launcher_command(&row, 1, &exec, &id_row, &target_row);
        }
    });
    sandbox_target.connect_apply({
        let row = row.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        move |_| {
            let exec = sandbox_exec.clone();
            let id_row = sandbox_run_id.clone();
            let target_row = sandbox_target.clone();
            save_sandbox_inputs(&exec, &id_row, &target_row);
            refresh_launcher_command(&row, 1, &exec, &id_row, &target_row);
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
        let row = row.clone();
        let sandbox_preset = sandbox_preset.clone();
        move |button| {
            let mut s = settings::get();
            let preset = sandbox_preset.selected();
            let name = match preset {
                1 => "appmanager",
                2 => "custom",
                _ => "none",
            };
            let cmd = row.text().trim().to_string();
            let entry = match name {
                "none" => &mut s.launcher.none,
                "appmanager" => &mut s.launcher.appmanager,
                _ => &mut s.launcher.custom,
            };
            entry.launcher_command = (!cmd.is_empty()).then_some(cmd);
            settings::set(s);
            crate::ui::firefoxpwa_settings::confirm_update_all_sites(&dialog, button, None);
        }
    });

    let group = adw::PreferencesGroup::builder()
        .title("Launch options")
        .description(
            "Override how web apps are launched. The command is placed before \
             `site launch` in every web app's desktop entry. Leave empty to use \
             the default firefoxpwa launcher. Paths with spaces must use double quotes.",
        )
        .build();
    group.add(&sandbox_preset);
    group.add(&sandbox_value);
    group.add(&sandbox_exec);
    group.add(&sandbox_run_id);
    group.add(&sandbox_target);
    group.add(&row);
    group.add(&apply_row);

    let page = adw::PreferencesPage::builder()
        .title("Launch Options")
        .icon_name(first_icon(&[
            "system-run-symbolic",
            "media-playback-start-symbolic",
            "application-x-executable-symbolic",
        ]))
        .build();
    page.add(&group);
    page
}