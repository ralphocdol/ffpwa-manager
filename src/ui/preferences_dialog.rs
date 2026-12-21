use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;

use crate::ui::util::first_icon;
use crate::{settings, style};

pub fn present(parent: &impl IsA<gtk::Widget>) {
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Preferences");

    // If I ever need more: dialog.add(&behaviour_page());
    dialog.add(&appearance_page());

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


