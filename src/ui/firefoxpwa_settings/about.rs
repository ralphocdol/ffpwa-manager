use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use adw::gio;

fn credit_group() -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Powered by PWAsForFirefox")
        .description(
            "Settings and the runtime are managed by the firefoxpwa connector from \
             PWAsForFirefox, an independent project.",
        )
        .build();

    let row = adw::ActionRow::builder()
        .title("PWAsForFirefox")
        .subtitle("filips123/PWAsForFirefox · MPL-2.0")
        .build();
    let source = gtk::Button::builder()
        .label("Source Code")
        .valign(gtk::Align::Center)
        .build();
    source.connect_clicked(|_| {
        let _ = gio::AppInfo::launch_default_for_uri(
            "https://github.com/filips123/PWAsForFirefox",
            None::<&gio::AppLaunchContext>,
        );
    });
    let website = gtk::Button::builder()
        .label("Website")
        .valign(gtk::Align::Center)
        .build();
    website.connect_clicked(|_| {
        let _ = gio::AppInfo::launch_default_for_uri(
            "https://pwasforfirefox.filips.si/",
            None::<&gio::AppLaunchContext>,
        );
    });
    row.add_suffix(&source);
    row.add_suffix(&website);

    group.add(&row);
    group
}

pub(super) fn build() -> adw::PreferencesGroup {
    credit_group()
}
