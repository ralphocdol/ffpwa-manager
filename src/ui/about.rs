use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;

pub fn present(parent: &impl IsA<gtk::Widget>) {
    let dialog = adw::AboutDialog::builder()
        .application_name("FFPWA Manager")
        .application_icon("io.github.ralphocdol.ffpwamanager")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("Ralph Ocdol")
        .copyright("© 2026 Ralph Ocdol")
        .license("GPL-3.0-or-later")
        .comments("Manage web apps installed with firefoxpwa")
        .build();

    dialog.add_link("Source Code", "https://github.com/ralphocdol/ffpwa-manager");

    dialog.add_link("Support", "https://ko-fi.com/ralphoc");

    dialog.add_acknowledgement_section(
        Some("Special Thanks"),
        &["Filip Štamcar (PWAsForFirefox)", "Mozilla (Firefox)"],
    );

    dialog.add_acknowledgement_section(
        Some("Tooling"),
        &["TheAssassin (linuxdeploy)", "Simon Peter (appimagetool)"],
    );

    dialog.add_legal_section("PWAsForFirefox", None, gtk::License::Mpl20, None);

    dialog.present(Some(parent));
}
