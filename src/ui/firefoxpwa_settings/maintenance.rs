use super::Shared;
use crate::connector;
use adw::gtk;
use adw::prelude::*;
use adw::{gio, glib};
use libadwaita as adw;
use std::rc::Rc;

pub(super) fn build(shared: &Shared) -> adw::PreferencesGroup {
    let dialog = shared.dialog.clone();
    let on_changed = Rc::clone(&shared.on_changed);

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
    shared.action_buttons.add_widget(&update_all_button);
    shared.action_buttons.add_widget(&patch_all_button);

    actions.add(&update_all_row);
    actions.add(&patch_all_row);

    update_all_button.connect_clicked({
        let dialog = dialog.clone();
        let button = update_all_button.clone();
        let on_changed = Rc::clone(&on_changed);
        move |_| {
            let manifest_check = gtk::CheckButton::builder()
                .label("Perform manifest updates")
                .active(false)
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
    actions
}
