use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;

use crate::profiles::Profile;

fn opt(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

pub fn present(
    parent: &impl IsA<gtk::Widget>,
    profile: &Profile,
    on_save: impl Fn(Option<String>, Option<String>) + 'static,
) {
    let name_row = adw::EntryRow::builder().title("Name").build();
    name_row.set_text(profile.name.as_deref().unwrap_or_default());

    let desc_row = adw::EntryRow::builder().title("Description").build();
    desc_row.set_text(profile.description.as_deref().unwrap_or_default());

    let details = adw::PreferencesGroup::new();
    details.add(&name_row);
    details.add(&desc_row);

    // Read-only ID with a copy button
    let id_row = adw::ActionRow::builder()
        .title("Profile ID")
        .subtitle(profile.ulid.as_str())
        .subtitle_selectable(true)
        .css_classes(["property"])
        .build();

    let copy = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text("Copy ID")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let ulid = profile.ulid.clone();
    copy.connect_clicked(move |btn| {
        btn.clipboard().set_text(&ulid);
        btn.set_icon_name("object-select-symbolic");
        let btn = btn.clone();
        adw::glib::timeout_add_seconds_local_once(1, move || {
            btn.set_icon_name("edit-copy-symbolic");
        });
    });
    id_row.add_suffix(&copy);

    let id_group = adw::PreferencesGroup::new();
    id_group.add(&id_row);

    let page = adw::PreferencesPage::new();
    page.add(&details);
    page.add(&id_group);

    let cancel = gtk::Button::with_label("Cancel");
    let save = gtk::Button::builder()
        .label("Save")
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
    toolbar.set_content(Some(&page));

    let dialog = adw::Dialog::builder()
        .title("Edit Profile")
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

    dialog.present(Some(parent));
}