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
        toolbar.add_top_bar(&adw::HeaderBar::new());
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
                .css_classes(["heading"])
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
                .css_classes(["dim-label", "numeric", "count-badge"])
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