use super::Shared;
use crate::ui::util::first_icon;
use crate::{launcher, settings};
use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::rc::Rc;

pub(super) fn launch_options_visible() -> bool {
    let s = settings::get();
    s.uses_managed() && crate::runtime::runtime() != crate::runtime::Runtime::Flatpak
}

#[derive(Clone)]
struct LauncherPrefix {
    row: adw::PreferencesRow,
    view: gtk::TextView,
    reset: gtk::Button,
}

impl LauncherPrefix {
    fn text(&self) -> String {
        let buffer = self.view.buffer();
        let start = buffer.start_iter();
        let end = buffer.end_iter();
        buffer.text(&start, &end, false).to_string()
    }

    fn set_text(&self, text: &str) {
        self.view.buffer().set_text(text);
    }

    fn set_editable(&self, editable: bool) {
        self.view.set_editable(editable);
        self.view
            .set_cursor_from_name((!editable).then_some("default"));
        self.reset.set_visible(editable);
    }
}

fn build_launcher_prefix() -> LauncherPrefix {
    let view = gtk::TextView::builder()
        .editable(true)
        .wrap_mode(gtk::WrapMode::Char)
        .build();
    view.add_css_class("launcher-prefix-view");
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&view)
        .min_content_height(96)
        .hexpand(true)
        .vexpand(true)
        .build();

    let title = gtk::Label::builder()
        .label("Launcher prefix")
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .hexpand(true)
        .build();
    title.add_css_class("title");
    let reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .valign(gtk::Align::Center)
        .build();
    let header = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .build();
    header.append(&title);
    header.append(&reset);

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    content.append(&header);
    content.append(&scrolled);

    let row = adw::PreferencesRow::builder()
        .title("Launcher prefix")
        .build();
    row.set_child(Some(&content));
    row.set_tooltip_text(Some(
        "Command placed before `site launch` in every web app's desktop entry.",
    ));

    LauncherPrefix { row, view, reset }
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

pub(super) fn build(shared: &Shared) -> adw::PreferencesPage {
    let dialog = shared.dialog.clone();
    let on_changed = Rc::clone(&shared.on_changed);

    let default_text = launcher::self_launcher().unwrap_or_default();
    let prefix = build_launcher_prefix();
    let s0 = settings::get();
    let preset_name = s0.selected_preset();
    let row_text = if preset_name == "none" {
        default_text.clone()
    } else {
        s0.launcher_command(preset_name)
            .map(str::to_string)
            .filter(|command| !command.trim().is_empty())
            .unwrap_or_else(|| default_text.clone())
    };
    prefix.set_text(&row_text);

    prefix.reset.connect_clicked({
        let prefix = prefix.clone();
        let default_text_reset = default_text.clone();
        move |_| prefix.set_text(&default_text_reset)
    });
    {
        let prefix = prefix.clone();
        let default_text = default_text.clone();
        prefix
            .reset
            .set_sensitive(prefix.text().trim() != default_text.as_str());
        prefix.view.buffer().connect_changed(move |_| {
            prefix
                .reset
                .set_sensitive(prefix.text().trim() != default_text.as_str());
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

    fn update_sandbox_value_row(
        row: &adw::EntryRow,
        preset: u32,
        exec: &adw::EntryRow,
        id_row: &adw::EntryRow,
        target_row: &adw::EntryRow,
        launcher_row: &LauncherPrefix,
        app_id_reset: &gtk::Button,
        default_text: &str,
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
                app_id_reset.set_visible(false);
            }
            _ => {
                row.set_visible(false);
                exec.set_visible(false);
                id_row.set_visible(false);
                target_row.set_visible(false);
                launcher_row.set_editable(false);
                launcher_row.set_text(default_text);
                app_id_reset.set_visible(false);
            }
        }
    }

    fn refresh_launcher_command(
        row: &LauncherPrefix,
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

    update_sandbox_value_row(
        &sandbox_value,
        preset_index,
        &sandbox_exec,
        &sandbox_run_id,
        &sandbox_target,
        &prefix,
        &app_id_reset,
        &default_text,
    );
    refresh_launcher_command(
        &prefix,
        preset_index,
        &sandbox_exec,
        &sandbox_run_id,
        &sandbox_target,
    );

    sandbox_preset.connect_selected_notify({
        let dialog = dialog.clone();
        let sandbox_value = sandbox_value.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        let prefix = prefix.clone();
        let app_id_reset = app_id_reset.clone();
        let default_text = default_text.clone();
        move |row2| {
            let preset = row2.selected();
            let name = match preset { 1 => "appmanager", 2 => "custom", _ => "none" };
            let s = settings::get();
            let entry = match name {
                "appmanager" => &s.launcher.appmanager,
                "custom" => &s.launcher.custom,
                _ => &s.launcher.none,
            };
            update_sandbox_value_row(
                &sandbox_value,
                preset,
                &sandbox_exec,
                &sandbox_run_id,
                &sandbox_target,
                &prefix,
                &app_id_reset,
                &default_text,
            );
            sandbox_value.set_text(entry.app_id.as_deref().unwrap_or(""));
            if preset == 2 {
                let cmd = s
                    .launcher_command(name)
                    .map(str::to_string)
                    .unwrap_or_else(|| default_text.clone());
                prefix.set_text(&cmd);
            }
            refresh_launcher_command(
                &prefix,
                preset,
                &sandbox_exec,
                &sandbox_run_id,
                &sandbox_target,
            );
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
        let prefix = prefix.clone();
        let app_id_reset = app_id_reset.clone();
        let default_text = default_text.clone();
        move |row2| {
            let preset = sandbox_preset.selected();
            update_sandbox_value_row(
                &sandbox_value,
                preset,
                &sandbox_exec,
                &sandbox_run_id,
                &sandbox_target,
                &prefix,
                &app_id_reset,
                &default_text,
            );
            if preset == 2 {
                let s = settings::get();
                let cmd = s
                    .launcher_command("custom")
                    .map(str::to_string)
                    .unwrap_or_else(|| default_text.clone());
                prefix.set_text(&cmd);
            }
            refresh_launcher_command(
                &prefix,
                preset,
                &sandbox_exec,
                &sandbox_run_id,
                &sandbox_target,
            );
            apply_sandbox(&dialog, preset, row2.text().trim().to_string());
        }
    });
    sandbox_exec.connect_apply({
        let prefix = prefix.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        move |_| {
            let exec = sandbox_exec.clone();
            let id_row = sandbox_run_id.clone();
            let target_row = sandbox_target.clone();
            save_sandbox_inputs(&exec, &id_row, &target_row);
            refresh_launcher_command(&prefix, 1, &exec, &id_row, &target_row);
        }
    });
    sandbox_run_id.connect_apply({
        let prefix = prefix.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        move |_| {
            let exec = sandbox_exec.clone();
            let id_row = sandbox_run_id.clone();
            let target_row = sandbox_target.clone();
            save_sandbox_inputs(&exec, &id_row, &target_row);
            refresh_launcher_command(&prefix, 1, &exec, &id_row, &target_row);
        }
    });
    sandbox_target.connect_apply({
        let prefix = prefix.clone();
        let sandbox_exec = sandbox_exec.clone();
        let sandbox_run_id = sandbox_run_id.clone();
        let sandbox_target = sandbox_target.clone();
        move |_| {
            let exec = sandbox_exec.clone();
            let id_row = sandbox_run_id.clone();
            let target_row = sandbox_target.clone();
            save_sandbox_inputs(&exec, &id_row, &target_row);
            refresh_launcher_command(&prefix, 1, &exec, &id_row, &target_row);
        }
    });

    let make_update_row = {
        let dialog = dialog.clone();
        let prefix = prefix.clone();
        let sandbox_preset = sandbox_preset.clone();
        let on_changed = Rc::clone(&on_changed);
        let action_buttons = shared.action_buttons.clone();
        move |subtitle: &str, save_prefix: bool| {
            let apply_row = adw::ActionRow::builder()
                .title("Update all web apps")
                .subtitle(subtitle)
                .build();
            let apply_button = gtk::Button::builder()
                .label("Update")
                .valign(gtk::Align::Center)
                .build();
            apply_row.add_suffix(&apply_button);
            apply_row.set_activatable_widget(Some(&apply_button));
            action_buttons.add_widget(&apply_button);
            apply_button.connect_clicked({
                let dialog = dialog.clone();
                let prefix = prefix.clone();
                let sandbox_preset = sandbox_preset.clone();
                let on_changed = Rc::clone(&on_changed);
                move |button| {
                    if save_prefix && launch_options_visible() {
                        let mut s = settings::get();
                        let preset = sandbox_preset.selected();
                        let cmd = prefix.text().trim().to_string();
                        match preset {
                            0 => s.launcher.none.launcher_command = None,
                            1 => {
                                s.launcher.appmanager.launcher_command =
                                    (!cmd.is_empty()).then_some(cmd)
                            }
                            _ => {
                                s.launcher.custom.launcher_command =
                                    (!cmd.is_empty()).then_some(cmd)
                            }
                        }
                        settings::set(s);
                    }
                    super::maintenance::confirm_update_all_sites(&dialog, button, Some(Rc::clone(&on_changed)));
                }
            });
            apply_row
        }
    };

    let group = adw::PreferencesGroup::builder()
        .title("Launch Options")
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
    group.add(&prefix.row);

    let visible = launch_options_visible();
    let apply_row = make_update_row(
        "Save the launcher prefix and re-register every web app with the system.",
        true,
    );
    group.add(&apply_row);
    group.set_visible(visible);
    *shared.launch_ui.borrow_mut() = Some(group.clone());

    let action_row = make_update_row("Re-register every web app with the system.", false);
    action_row.set_visible(!visible);
    *shared.update_all_action_row.borrow_mut() = Some(action_row.clone());

    let actions = super::maintenance::build(shared);
    actions.add(&action_row);

    let page = adw::PreferencesPage::builder()
        .title("Launching")
        .icon_name(first_icon(&[
            "system-run-symbolic",
            "media-playback-start-symbolic",
            "application-x-executable-symbolic",
        ]))
        .build();
    let banner_group = adw::PreferencesGroup::new();
    let experimental = adw::Banner::builder()
        .title("Experimental")
        .revealed(true)
        .build();
    experimental.add_css_class("warning");
    experimental.add_css_class("experimental-banner");
    banner_group.add(&experimental);
    group
        .bind_property("visible", &banner_group, "visible")
        .sync_create()
        .build();

    page.add(&banner_group);
    page.add(&group);
    page.add(&actions);
    page
}
