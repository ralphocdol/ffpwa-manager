use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::profiles::App;

#[derive(Clone)]
pub struct Content {
    pub page: adw::NavigationPage,
    pub edit_button: gtk::Button,
    grid: gtk::FlowBox,
    description: gtk::Label,
    on_activate: Rc<RefCell<Option<Box<dyn Fn(&App)>>>>,
}

impl Content {
    pub fn new() -> Self {
        let grid = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .homogeneous(true)
            .min_children_per_line(1)
            .max_children_per_line(8)
            .row_spacing(12)
            .column_spacing(12)
            .margin_top(18)
            .margin_bottom(18)
            .margin_start(18)
            .margin_end(18)
            .valign(gtk::Align::Start)
            .build();

        let scroll = gtk::ScrolledWindow::builder()
            .child(&grid)
            .vexpand(true)
            .build();

        let description = gtk::Label::builder()
            .halign(gtk::Align::Center)
            .justify(gtk::Justification::Center)
            .wrap(true)
            .margin_bottom(12)
            .margin_start(18)
            .margin_end(18)
            .css_classes(["title-4"])
            .build();

        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        body.append(&description);
        body.append(&scroll);

        let toolbar = adw::ToolbarView::new();
        let edit_button = gtk::Button::builder()
            .icon_name("document-edit-symbolic")
            .tooltip_text("Edit profile")
            .visible(false)
            .build();

        let header = adw::HeaderBar::new();
        header.pack_end(&edit_button);
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&body));

        let page = adw::NavigationPage::new(&toolbar, "FirefoxPWA Manager");

        Self {
            page,
            edit_button,
            grid,
            description,
            on_activate: Rc::new(RefCell::new(None)),
        }
    }

    pub fn connect_app_activated(&self, f: impl Fn(&App) + 'static) {
        *self.on_activate.borrow_mut() = Some(Box::new(f));
    }

    pub fn show_apps(&self, apps: &[&App]) {
        while let Some(child) = self.grid.first_child() {
            self.grid.remove(&child);
        }
        for app in apps {
            let card = card(app);
            card.add_css_class("activatable");
            card.set_cursor_from_name(Some("pointer"));

            let handler = Rc::clone(&self.on_activate);
            let app = App::clone(app);

            let last_click = Rc::new(RefCell::new(std::time::Instant::now()));
            let click = gtk::GestureClick::new();
            click.connect_released(move |_, _, _, _| {
                let mut last = last_click.borrow_mut();
                if last.elapsed() < std::time::Duration::from_millis(500) {
                    return;
                }
                *last = std::time::Instant::now();
                drop(last);
                if let Some(f) = handler.borrow().as_ref() {
                    f(&app);
                }
            });
            card.add_controller(click);

            self.grid.insert(&card, -1);
        }
    }

    pub fn set_header(&self, title: &str, description: &str) {
        self.page.set_title(title);

        if description.is_empty() {
            let attrs = gtk::pango::AttrList::new();
            attrs.insert(gtk::pango::AttrInt::new_style(gtk::pango::Style::Italic));
            attrs.insert(gtk::pango::AttrInt::new_weight(gtk::pango::Weight::Normal));

            self.description.set_label("No description provided");
            self.description.set_attributes(Some(&attrs));
            self.description.add_css_class("dim-label");
        } else {
            self.description.set_label(description);
            self.description.set_attributes(None::<&gtk::pango::AttrList>);
            self.description.remove_css_class("dim-label");
        }
    }

    pub fn set_editable(&self, editable: bool) {
        self.edit_button.set_visible(editable);
    }
}

fn card(app: &App) -> gtk::Box {
    let icon = gtk::Image::builder()
        .icon_name(format!("FFPWA-{}", app.ulid))
        .pixel_size(48)
        .valign(gtk::Align::Center)
        .build();

    let name = gtk::Label::builder()
        .label(app.display_name())
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .ellipsize(adw::gtk::pango::EllipsizeMode::End)
        .max_width_chars(20)
        .css_classes(["heading"])
        .build();

    let url = gtk::Label::builder()
        .label(app.url())
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .ellipsize(adw::gtk::pango::EllipsizeMode::End)
        .max_width_chars(24)
        .css_classes(["dim-label", "caption"])
        .build();

    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .valign(gtk::Align::Center)
        .hexpand(true)
        .build();
    text.append(&name);
    text.append(&url);

    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .margin_top(0)
        .width_request(280)
        .height_request(84)
        .css_classes(["card"])
        .build();
    icon.set_margin_start(14);
    text.set_margin_end(14);
    card.append(&icon);
    card.append(&text);
    card
}