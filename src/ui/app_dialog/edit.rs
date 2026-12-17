use adw::gtk;
use adw::prelude::*;
use adw::{gio, glib};
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::connector::{self, SiteUpdate};
use crate::profiles::App;
use crate::ui::util::first_icon;

use super::{Form, custom_or_none, opt};

struct Mode {
    id: &'static str,
    short: &'static str,
    long: &'static str,
    manifest: bool,
    icons: bool,
}

#[rustfmt::skip]
static MODES: [Mode; 4] = [
    Mode { id: "all", short: "Apply & Refresh", long: "Apply and refresh manifest & icons", manifest: true, icons: true },
    Mode { id: "manifest", short: "Apply + Manifest", long: "Apply and refresh manifest only", manifest: true, icons: false },
    Mode { id: "icons", short: "Apply + Icons", long: "Apply and refresh icons only", manifest: false, icons: true },
    Mode { id: "none", short: "Apply", long: "Apply only (no refresh)", manifest: false, icons: false },
];

fn mode(id: &str) -> &'static Mode {
    MODES.iter().find(|m| m.id == id).unwrap_or(&MODES[0])
}

pub(super) fn wire_edit(
    dialog: &adw::Dialog,
    header: &adw::HeaderBar,
    banner: &adw::Banner,
    form: &Rc<Form>,
    app: &App,
    on_done: Rc<dyn Fn(String)>,
) {
    let manifest_cats = app.manifest_categories();
    let manifest_keys = app.manifest_keywords();

    // Split Apply button: the menu picks what Apply does
    let menu = gio::Menu::new();
    for m in MODES.iter() {
        let item = gio::MenuItem::new(Some(m.long), None);
        item.set_action_and_target_value(Some("save.mode"), Some(&m.id.to_variant()));
        menu.append_item(&item);
    }

    let apply = adw::SplitButton::builder()
        .label(mode("all").short)
        .menu_model(&menu)
        .css_classes(["suggested-action"])
        .can_shrink(true)
        .build();
    header.pack_end(&apply);

    // Launch the web app without leaving the dialog
    let launch_btn = gtk::Button::builder()
        .icon_name(first_icon(&[
            "external-link-symbolic",
            "web-browser-symbolic",
        ]))
        .tooltip_text("Launch web app")
        .css_classes(["raised"])
        .build();
    header.pack_end(&launch_btn);
    launch_btn.connect_clicked({
        let banner = banner.clone();
        let id = app.ulid.clone();
        move |btn| {
            banner.set_revealed(false);
            btn.set_sensitive(false);

            let btn = btn.clone();
            let banner = banner.clone();
            let id = id.clone();
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || connector::launch_site(&id)).await;

                let mut delay = 2;
                match result {
                    Ok(Ok(())) => {}
                    other => {
                        let message = match other {
                            Ok(Err(e)) => e,
                            _ => "The launch task failed unexpectedly".to_string(),
                        };
                        banner.set_title(&message);
                        banner.set_button_label(None);
                        banner.set_revealed(true);
                        delay = 5;
                    }
                }

                glib::timeout_add_seconds_local_once(delay, move || {
                    btn.set_sensitive(true);
                });
            });
        }
    });

    let current = Rc::new(RefCell::new("all".to_string()));
    let action =
        gio::SimpleAction::new_stateful("mode", Some(glib::VariantTy::STRING), &"all".to_variant());
    action.connect_activate({
        let current = Rc::clone(&current);
        let apply = apply.clone();
        move |action, param| {
            let Some(param) = param else { return };
            let Some(id) = param.get::<String>() else {
                return;
            };
            action.set_state(param);
            apply.set_label(mode(&id).short);
            *current.borrow_mut() = id;
        }
    });
    let group = gio::SimpleActionGroup::new();
    group.add_action(&action);
    dialog.insert_action_group("save", Some(&group));

    // Delete: the trash button opens a small popover that asks for confirmation
    let confirm = gtk::Button::builder()
        .label("Delete")
        .css_classes(["destructive-action"])
        .build();
    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    body.append(
        &gtk::Label::builder()
            .label("Delete this web app?")
            .css_classes(["heading"])
            .build(),
    );
    body.append(
        &gtk::Label::builder()
            .label("Its browser data stays in the profile.")
            .css_classes(["dim-label"])
            .wrap(true)
            .max_width_chars(28)
            .build(),
    );
    body.append(&confirm);
    let popover = gtk::Popover::builder().child(&body).build();
    let delete_btn = gtk::MenuButton::builder()
        .icon_name(first_icon(&[
            "user-trash-symbolic",
            "edit-delete-symbolic",
        ]))
        .tooltip_text("Delete web app")
        .popover(&popover)
        .css_classes(["raised", "destructive-action"])
        .build();
    header.pack_start(&delete_btn);

    confirm.connect_clicked({
        let popover = popover.clone();
        let delete_btn = delete_btn.clone();
        let apply = apply.clone();
        let banner = banner.clone();
        let dialog = dialog.clone();
        let on_done = Rc::clone(&on_done);
        let id = app.ulid.clone();
        let profile = app.profile.clone();
        move |_| {
            popover.popdown();
            banner.set_revealed(false);
            delete_btn.set_sensitive(false);
            apply.set_sensitive(false);

            let delete_btn = delete_btn.clone();
            let apply = apply.clone();
            let banner = banner.clone();
            let dialog = dialog.clone();
            let on_done = Rc::clone(&on_done);
            let id = id.clone();
            let profile = profile.clone();
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || connector::uninstall_site(&id)).await;

                match result {
                    Ok(Ok(())) => {
                        dialog.close();
                        on_done(profile);
                    }
                    other => {
                        delete_btn.set_sensitive(true);
                        apply.set_sensitive(true);
                        let message = match other {
                            Ok(Err(e)) => e,
                            _ => "The delete task failed unexpectedly".to_string(),
                        };
                        banner.set_title(&message);
                        banner.set_button_label(None);
                        banner.set_revealed(true);
                    }
                }
            });
        }
    });

    // skip_refresh = true is the "Save without refresh" retry
    let id = app.ulid.clone();
    let profile = app.profile.clone();
    let do_save: Rc<dyn Fn(bool)> = Rc::new({
        let form = Rc::clone(form);
        let apply = apply.clone();
        let banner = banner.clone();
        let action = action.clone();
        let current = Rc::clone(&current);
        move |skip_refresh| {
            if skip_refresh {
                action.activate(Some(&"none".to_variant()));
            }

            let m = mode(&current.borrow());
            let update = SiteUpdate {
                id: id.clone(),
                name: opt(&form.name_row.text()),
                description: opt(&form.desc_row.text()),
                start_url: opt(&form.start_row.text()),
                icon_url: opt(&form.icon_url()),
                categories: custom_or_none(form.cats.values(), &manifest_cats),
                keywords: custom_or_none(form.keys.values(), &manifest_keys),
                launch_on_login: form.login_row.is_active(),
                launch_on_browser: form.browser_row.is_active(),
                update_manifest: m.manifest,
                update_icons: m.icons,
            };
            let refreshing = m.manifest || m.icons;

            banner.set_revealed(false);
            apply.set_label("Applying...");
            apply.set_sensitive(false);

            let apply = apply.clone();
            let banner = banner.clone();
            let on_done = Rc::clone(&on_done);
            let profile = profile.clone();
            let current = Rc::clone(&current);
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || connector::update_site(update)).await;
                apply.set_sensitive(true);

                match result {
                    Ok(Ok(())) => {
                        apply.set_label("Applied!");
                        let apply = apply.clone();
                        glib::timeout_add_seconds_local_once(2, move || {
                            apply.set_label(mode(&current.borrow()).short);
                        });
                        on_done(profile);
                    }
                    other => {
                        apply.set_label(mode(&current.borrow()).short);
                        let message = match other {
                            Ok(Err(e)) => e,
                            _ => "The save task failed unexpectedly".to_string(),
                        };
                        banner.set_title(&message);
                        banner.set_button_label(if refreshing {
                            Some("Save without refresh")
                        } else {
                            None
                        });
                        banner.set_revealed(true);
                    }
                }
            });
        }
    });

    apply.connect_clicked({
        let do_save = Rc::clone(&do_save);
        move |_| do_save(false)
    });
    banner.connect_button_clicked({
        let do_save = Rc::clone(&do_save);
        move |_| do_save(true)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_mode_looks_up_known_ids_and_falls_back() {
        let manifest = mode("manifest");
        assert_eq!(manifest.id, "manifest");
        assert!(manifest.manifest);
        assert!(!manifest.icons);

        let icons = mode("icons");
        assert_eq!(icons.id, "icons");
        assert!(!icons.manifest);
        assert!(icons.icons);

        assert_eq!(mode("unknown").id, "all");
    }
}
