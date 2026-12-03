use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::profiles::App;
use crate::connector;

#[derive(Clone)]
pub struct Content {
    pub page: adw::NavigationPage,
    pub edit_button: gtk::Button,
    grid: gtk::FlowBox,
    title: gtk::Label,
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


        let title = gtk::Label::builder()
            .css_classes(["title-2"])
            .halign(gtk::Align::Start)
            .hexpand(false)
            .wrap(false)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(40)
            .margin_start(12)
            .margin_end(12)
            .build();

        let description = gtk::Label::builder()
            .halign(gtk::Align::Start)
            .wrap(true)
            .lines(3)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .margin_bottom(6)
            .margin_start(18)
            .margin_end(18)
            .css_classes(["dimmed"])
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

        // Add menu, top-left
        let add_menu = gtk::gio::Menu::new();
        add_menu.append(Some("Install a new site"), Some("app.add-webapp"));
        add_menu.append(Some("Create a new profile"), Some("app.add-profile"));

        let add_button = gtk::MenuButton::builder()
            .icon_name("window-new-symbolic")
            .tooltip_text("Add")
            .menu_model(&add_menu)
            .build();

        // Main menu, top-right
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
        header.set_show_title(false);
        header.pack_start(&title);
        header.pack_end(&menu_button);
        header.pack_end(&add_button);
        header.pack_end(&edit_button);
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&body));

        let page = adw::NavigationPage::new(&toolbar, "FirefoxPWA Manager");

        Self {
            page,
            edit_button,
            grid,
            title,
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

            // Built before `app` is cloned into the click handler below
            let launch = launch_button(&app.ulid);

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

            // The launch button floats over the card's top-right corner
            let overlay = gtk::Overlay::new();
            overlay.set_child(Some(&card));
            overlay.add_overlay(&launch);

            self.grid.insert(&overlay, -1);
        }
    }

    pub fn set_header(&self, title: &str, description: &str) {
        self.title.set_label(title);
        self.title.set_tooltip_text(Some(title));
        self.description.set_tooltip_text(Some(description));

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
    text.set_margin_end(30);
    card.append(&icon);
    card.append(&text);
    card
}

fn launch_button(id: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("external-link-symbolic")
        .tooltip_text("Launch web app")
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(8)
        .margin_end(8)
        .css_classes(["flat", "circular", "launch-button"])
        .build();

    let id = id.to_string();
    button.connect_clicked(move |btn| {
        btn.set_sensitive(false);

        let btn = btn.clone();
        let id = id.clone();
        adw::glib::spawn_future_local(async move {
            let result = adw::gio::spawn_blocking(move || connector::launch_site(&id)).await;

            let mut delay = 2;
            if !matches!(result, Ok(Ok(()))) {
                let message = match result {
                    Ok(Err(e)) => e,
                    _ => "The launch task failed unexpectedly".to_string(),
                };
                btn.set_icon_name("dialog-error-symbolic");
                btn.set_tooltip_text(Some(&message));
                delay = 5;
            }

            adw::glib::timeout_add_seconds_local_once(delay, move || {
                btn.set_icon_name("external-link-symbolic");
                btn.set_tooltip_text(Some("Launch web app"));
                btn.set_sensitive(true);
            });
        });
    });

    button
}