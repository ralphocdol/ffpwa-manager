use adw::gtk;
use adw::prelude::*;
use adw::{gio, glib};
use libadwaita as adw;
use std::rc::Rc;

use crate::connector;
use crate::profiles::Profile;
use crate::ui::util::first_icon;

const DEFAULT_PROFILE: &str = "00000000000000000000000000";

fn opt(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// Read-only ID with a copy button
fn id_group(profile: &Profile) -> adw::PreferencesGroup {
    let id_row = adw::ActionRow::builder()
        .title("Profile ID")
        .subtitle(profile.ulid.as_str())
        .subtitle_selectable(true)
        .css_classes(["property"])
        .build();

    let copy = gtk::Button::builder()
        .icon_name(first_icon(&[
            "edit-copy-symbolic",
            "edit-select-all-symbolic",
        ]))
        .tooltip_text("Copy ID")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let ulid = profile.ulid.clone();
    copy.connect_clicked(move |btn| {
        btn.clipboard().set_text(&ulid);
        btn.set_icon_name(first_icon(&[
            "object-select-symbolic",
            "emblem-ok-symbolic",
        ]));
        let btn = btn.clone();
        glib::timeout_add_seconds_local_once(1, move || {
            btn.set_icon_name(first_icon(&[
                "edit-copy-symbolic",
                "edit-select-all-symbolic",
            ]));
        });
    });
    id_row.add_suffix(&copy);

    let group = adw::PreferencesGroup::new();
    group.add(&id_row);
    group
}

fn delete_control(
    is_default: bool,
    app_count: usize,
) -> (gtk::MenuButton, gtk::Popover, gtk::Button) {
    let (title, detail, action) = if is_default {
        (
            "Reset the default profile?",
            "The default profile can't be removed. Its web apps and all their data will be cleared."
                .to_string(),
            "Reset",
        )
    } else {
        let detail = match app_count {
            0 => "This removes the profile and its data.".to_string(),
            1 => "This removes the profile, its 1 web app, and all their data.".to_string(),
            n => format!("This removes the profile, its {n} web apps, and all their data."),
        };
        ("Delete this profile?", detail, "Delete")
    };

    let confirm = gtk::Button::builder()
        .label(action)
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
            .label(title)
            .css_classes(["heading"])
            .build(),
    );
    body.append(
        &gtk::Label::builder()
            .label(detail.as_str())
            .css_classes(["dim-label"])
            .wrap(true)
            .max_width_chars(30)
            .build(),
    );
    body.append(&confirm);

    let popover = gtk::Popover::builder().child(&body).build();
    let button = gtk::MenuButton::builder()
        .icon_name(first_icon(&[
            "user-trash-symbolic",
            "edit-delete-symbolic",
        ]))
        .tooltip_text(if is_default {
            "Reset profile"
        } else {
            "Delete profile"
        })
        .popover(&popover)
        .css_classes(["raised", "destructive-action"])
        .build();

    (button, popover, confirm)
}

pub fn present(
    parent: &impl IsA<gtk::Widget>,
    profile: Option<&Profile>,
    app_count: usize,
    on_save: impl Fn(Option<String>, Option<String>) + 'static,
    on_deleted: impl Fn() + 'static,
) {
    let name_row = adw::EntryRow::builder().title("Name").build();
    name_row.set_text(profile.and_then(|p| p.name.as_deref()).unwrap_or_default());

    let desc_row = adw::EntryRow::builder().title("Description").build();
    desc_row.set_text(
        profile
            .and_then(|p| p.description.as_deref())
            .unwrap_or_default(),
    );

    let details = adw::PreferencesGroup::new();
    details.add(&name_row);
    details.add(&desc_row);

    let page = adw::PreferencesPage::new();
    page.add(&details);
    if let Some(profile) = profile {
        page.add(&id_group(profile));
    }

    let editing = profile.is_some();

    let banner = adw::Banner::builder().use_markup(false).build();

    let cancel = gtk::Button::with_label("Close");
    let save = gtk::Button::builder()
        .label(if editing { "Apply" } else { "Create" })
        .css_classes(["suggested-action"])
        .build();

    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    header.pack_start(&cancel);
    header.pack_end(&save);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.add_top_bar(&banner);
    toolbar.set_content(Some(&page));

    let dialog = adw::Dialog::builder()
        .title(if editing {
            "Edit Profile"
        } else {
            "New Profile"
        })
        .content_width(420)
        .child(&toolbar)
        .build();

    cancel.connect_clicked({
        let dialog = dialog.clone();
        move |_| {
            dialog.close();
        }
    });

    save.connect_clicked({
        let dialog = dialog.clone();
        move |_| {
            on_save(opt(&name_row.text()), opt(&desc_row.text()));
            dialog.close();
        }
    });

    // Delete is only offered when editing
    if let Some(profile) = profile {
        let (delete_btn, popover, confirm) =
            delete_control(profile.ulid == DEFAULT_PROFILE, app_count);
        header.pack_start(&delete_btn);

        let on_deleted: Rc<dyn Fn()> = Rc::new(on_deleted);
        let id = profile.ulid.clone();
        confirm.connect_clicked({
            let popover = popover.clone();
            let delete_btn = delete_btn.clone();
            let save = save.clone();
            let banner = banner.clone();
            let dialog = dialog.clone();
            move |_| {
                popover.popdown();
                banner.set_revealed(false);
                delete_btn.set_sensitive(false);
                save.set_sensitive(false);

                let delete_btn = delete_btn.clone();
                let save = save.clone();
                let banner = banner.clone();
                let dialog = dialog.clone();
                let on_deleted = Rc::clone(&on_deleted);
                let id = id.clone();
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(move || connector::remove_profile(&id)).await;

                    match result {
                        Ok(Ok(())) => {
                            dialog.close();
                            on_deleted();
                        }
                        other => {
                            delete_btn.set_sensitive(true);
                            save.set_sensitive(true);
                            let message = match other {
                                Ok(Err(e)) => e,
                                _ => "The delete task failed unexpectedly".to_string(),
                            };
                            banner.set_title(&message);
                            banner.set_revealed(true);
                        }
                    }
                });
            }
        });
    }

    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_trims_and_drops_empty_values() {
        assert_eq!(opt("  hello ").as_deref(), Some("hello"));
        assert_eq!(opt(""), None);
        assert_eq!(opt("   "), None);
    }
}
