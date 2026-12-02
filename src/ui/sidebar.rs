use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;

#[derive(Clone)]
pub struct Sidebar {
    pub page: adw::NavigationPage,
    pub list: gtk::ListBox,
}

impl Sidebar {
    pub fn new() -> Self {
        let list = gtk::ListBox::new();
        list.add_css_class("navigation-sidebar");

        let toolbar = adw::ToolbarView::new();
        let menu = gtk::gio::Menu::new();
        let prefs_section = gtk::gio::Menu::new();
        prefs_section.append(Some("FirefoxPWA Settings"), Some("app.firefoxpwa"));
        let about_section = gtk::gio::Menu::new();
        about_section.append(Some("About FFPWA Manager"), Some("app.about"));
        menu.append_section(None, &prefs_section);
        menu.append_section(None, &about_section);

        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text("Main menu")
            .menu_model(&menu)
            .primary(true)
            .build();

        let header = adw::HeaderBar::new();
        header.pack_end(&menu_button);
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(
            &gtk::ScrolledWindow::builder().child(&list).build(),
        ));

        let page = adw::NavigationPage::new(&toolbar, "FFPWA Manager");

        Self { page, list }
    }

    pub fn set_items(&self, items: &[(String, String, usize)]) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }

        for (name, description, count) in items {
            let title = gtk::Label::builder()
                .label(name.as_str())
                .halign(gtk::Align::Start)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();

            let subtitle = gtk::Label::builder()
                .label(if description.is_empty() {
                    "-"
                } else {
                    description.as_str()
                })
                .halign(gtk::Align::Start)
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .css_classes(["dim-label", "caption"])
                .build();

            let text = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(2)
                .hexpand(true)
                .valign(gtk::Align::Center)
                .build();
            text.append(&title);
            text.append(&subtitle);

            let badge = gtk::Label::builder()
                .label(count.to_string())
                .valign(gtk::Align::Center)
                .css_classes(["dim-label", "numeric"])
                .visible(*count != 1)
                .build();

            let row_box = gtk::Box::builder()
                .orientation(gtk::Orientation::Horizontal)
                .spacing(8)
                .margin_top(10)
                .margin_bottom(10)
                .margin_start(6)
                .margin_end(10)
                .build();
            row_box.append(&text);
            row_box.append(&badge);

            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&row_box));
            if !description.is_empty() {
                row.set_tooltip_text(Some(&format!("{name}\n{description}")));
            }
            self.list.append(&row);
        }
    }
}