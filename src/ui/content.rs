use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::profiles::App;
use crate::ui::util::first_icon;

#[derive(Clone)]
pub struct Content {
    pub page: adw::ToolbarView,
    pub sidebar_toggle: gtk::ToggleButton,
    pub edit_button: gtk::Button,
    pub search_toggle: gtk::ToggleButton,
    pub search_clamp: adw::Clamp,
    pub search_bar: gtk::SearchBar,
    pub banner: adw::Banner,
    search_entry: gtk::SearchEntry,
    bar_search_entry: gtk::SearchEntry,
    syncing: Rc<Cell<bool>>,
    grid: gtk::FlowBox,
    stack: gtk::Stack,
    title: gtk::Label,
    description: gtk::Label,
    apps: Rc<RefCell<Vec<App>>>,
    on_activate: Rc<RefCell<Option<Box<dyn Fn(&App)>>>>,
    on_launch: Rc<RefCell<Option<Box<dyn Fn(&App)>>>>,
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

        let empty_search = adw::StatusPage::builder()
            .icon_name(first_icon(&[
                "edit-find-symbolic",
                "system-search-symbolic",
            ]))
            .title("No Results Found")
            .description("Try a different search.")
            .vexpand(true)
            .build();

        let stack = gtk::Stack::builder().vexpand(true).build();
        stack.add_named(&scroll, Some("grid"));
        stack.add_named(&empty_search, Some("empty"));
        stack.set_visible_child_name("grid");

        let title = gtk::Label::builder()
            .css_classes(["title-2"])
            .halign(gtk::Align::Start)
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(80)
            .build();

        let description = gtk::Label::builder()
            .halign(gtk::Align::Start)
            .wrap(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["dimmed"])
            .build();

        let profile = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .margin_start(24)
            .margin_end(80)
            .margin_top(4)
            .margin_bottom(6)
            .build();
        profile.append(&title);
        profile.append(&description);

        let banner = adw::Banner::builder()
            .use_markup(false)
            .css_classes(["warning"])
            .build();

        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        body.append(&banner);
        body.append(&profile);
        body.append(&stack);

        let toolbar = adw::ToolbarView::new();
        let edit_button = gtk::Button::builder()
            .icon_name(first_icon(&[
                "document-edit-symbolic",
                "edit-symbolic",
                "document-properties-symbolic",
            ]))
            .tooltip_text("Edit profile")
            .visible(false)
            .build();

        // Inline search in the header bar for wide windows
        let search_entry = gtk::SearchEntry::builder()
            .placeholder_text("Search web apps…")
            .hexpand(true)
            .build();
        let search_clamp = adw::Clamp::builder()
            .maximum_size(400)
            .tightening_threshold(300)
            .hexpand(true)
            .child(&search_entry)
            .build();

        // Collapsible search bar below the header for narrow/mobile windows
        let bar_search_entry = gtk::SearchEntry::builder()
            .placeholder_text("Search web apps…")
            .hexpand(true)
            .build();
        let bar_clamp = adw::Clamp::builder()
            .maximum_size(400)
            .hexpand(true)
            .child(&bar_search_entry)
            .build();
        let search_bar = gtk::SearchBar::builder()
            .child(&bar_clamp)
            .visible(false)
            .build();
        search_bar.connect_entry(&bar_search_entry);

        let search_toggle = gtk::ToggleButton::builder()
            .icon_name(first_icon(&[
                "edit-find-symbolic",
                "system-search-symbolic",
            ]))
            .tooltip_text("Search web apps (Ctrl+F or /)")
            .visible(false)
            .build();

        search_toggle
            .bind_property("active", &search_bar, "search-mode-enabled")
            .bidirectional()
            .sync_create()
            .build();

        // Add menu, top-right
        let add_menu = gtk::gio::Menu::new();
        add_menu.append(Some("Install a new site"), Some("app.add-webapp"));
        add_menu.append(Some("Create a new profile"), Some("app.add-profile"));

        let add_button = gtk::MenuButton::builder()
            .icon_name(first_icon(&[
                "window-new-symbolic",
                "list-add-symbolic",
                "value-increase-symbolic",
            ]))
            .tooltip_text("Add")
            .menu_model(&add_menu)
            .build();

        // Main menu, top-right
        let menu = gtk::gio::Menu::new();
        let prefs_section = gtk::gio::Menu::new();
        prefs_section.append(Some("Preferences"), Some("app.preferences"));
        prefs_section.append(Some("FirefoxPWA Settings"), Some("app.firefoxpwa"));
        let about_section = gtk::gio::Menu::new();
        about_section.append(Some("About FFPWA Manager"), Some("app.about"));
        menu.append_section(None, &prefs_section);
        menu.append_section(None, &about_section);

        let menu_button = gtk::MenuButton::builder()
            .icon_name(first_icon(&[
                "open-menu-symbolic",
                "view-more-symbolic",
            ]))
            .tooltip_text("Main menu")
            .menu_model(&menu)
            .primary(true)
            .build();

        let header = adw::HeaderBar::new();
        let sidebar_toggle = gtk::ToggleButton::builder()
            .icon_name(first_icon(&[
                "view-sidebar-start-symbolic",
                "sidebar-show-symbolic",
                "view-list-symbolic",
            ]))
            .tooltip_text("Show or hide the sidebar (F9)")
            .active(true)
            .build();
        header.pack_start(&sidebar_toggle);
        header.set_title_widget(Some(&search_clamp));
        header.pack_end(&menu_button);
        header.pack_end(&add_button);
        header.pack_end(&edit_button);
        header.pack_end(&search_toggle);
        toolbar.add_top_bar(&header);
        toolbar.add_top_bar(&search_bar);
        toolbar.set_content(Some(&body));

        let content = Self {
            page: toolbar,
            sidebar_toggle,
            edit_button,
            search_toggle,
            search_clamp,
            search_bar,
            search_entry,
            bar_search_entry,
            banner,
            syncing: Rc::new(Cell::new(false)),
            grid,
            stack,
            title,
            description,
            apps: Rc::new(RefCell::new(Vec::new())),
            on_activate: Rc::new(RefCell::new(None)),
            on_launch: Rc::new(RefCell::new(None)),
        };

        content.search_entry.connect_search_changed({
            let content = content.clone();
            move |_| {
                if !content.syncing.get() {
                    content.rebuild_grid();
                }
            }
        });
        content.bar_search_entry.connect_search_changed({
            let content = content.clone();
            move |_| {
                if !content.syncing.get() {
                    content.rebuild_grid();
                }
            }
        });
        content.search_entry.connect_stop_search(|entry| {
            entry.set_text("");
        });
        content.search_toggle.connect_visible_notify({
            let content = content.clone();
            move |toggle| {
                if toggle.is_visible() {
                    let text = content.search_entry.text();
                    content.syncing.set(true);
                    if content.bar_search_entry.text() != text {
                        content.bar_search_entry.set_text(&text);
                    }
                    content.search_bar.set_search_mode(!text.trim().is_empty());
                    content.syncing.set(false);
                    content.rebuild_grid();
                }
            }
        });
        content.search_clamp.connect_visible_notify({
            let content = content.clone();
            move |clamp| {
                if clamp.is_visible() {
                    let text = content.bar_search_entry.text();
                    content.syncing.set(true);
                    if content.search_entry.text() != text {
                        content.search_entry.set_text(&text);
                    }
                    content.syncing.set(false);
                    content.rebuild_grid();
                }
            }
        });

        content
    }

    pub fn focus_search(&self) {
        if self.search_clamp.is_visible() {
            self.search_entry.grab_focus();
        } else {
            self.search_bar.set_search_mode(true);
            self.bar_search_entry.grab_focus();
        }
    }

    pub fn connect_app_activated(&self, f: impl Fn(&App) + 'static) {
        *self.on_activate.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_app_launched(&self, f: impl Fn(&App) + 'static) {
        *self.on_launch.borrow_mut() = Some(Box::new(f));
    }

    pub fn show_apps(&self, apps: &[&App]) {
        *self.apps.borrow_mut() = apps.iter().map(|app| (*app).clone()).collect();
        self.rebuild_grid();
    }

    fn rebuild_grid(&self) {
        while let Some(child) = self.grid.first_child() {
            self.grid.remove(&child);
        }

        let query = if self.search_clamp.is_visible() {
            self.search_entry.text()
        } else {
            self.bar_search_entry.text()
        };
        let query = query.trim().to_lowercase();
        let apps = self.apps.borrow();
        let mut shown_count = 0;

        for app in apps.iter() {
            if !query.is_empty() && !matches_query(app, &query) {
                continue;
            }
            shown_count += 1;

            let (card, icon, spinner) = card(app);
            card.add_css_class("activatable");
            card.set_cursor_from_name(Some("pointer"));

            let handler = Rc::clone(&self.on_activate);
            let launch_handler = Rc::clone(&self.on_launch);
            let app = App::clone(app);
            let card_for_click = card.clone();
            let icon_for_click = icon.clone();
            let spinner_for_click = spinner.clone();
            let spin_token = Rc::new(Cell::new(0u32));

            let last_click = Rc::new(RefCell::new(std::time::Instant::now()));
            let click = gtk::GestureClick::new();
            click.connect_released(move |gesture, _, _, _| {
                let shift = gesture
                    .current_event_state()
                    .contains(gtk::gdk::ModifierType::SHIFT_MASK);
                if shift && gesture.current_button() == gtk::gdk::BUTTON_PRIMARY {
                    let token = spin_token.get().wrapping_add(1);
                    spin_token.set(token);
                    card_for_click.set_cursor_from_name(Some("progress"));
                    icon_for_click.set_opacity(0.25);
                    spinner_for_click.set_opacity(1.0);
                    spinner_for_click.set_spinning(false);
                    spinner_for_click.set_spinning(true);
                    let card_to_reset = card_for_click.clone();
                    let icon_to_reset = icon_for_click.clone();
                    let spinner_to_stop = spinner_for_click.clone();
                    let spin_token_for_timeout = Rc::clone(&spin_token);
                    gtk::glib::timeout_add_local_once(
                        std::time::Duration::from_millis(900),
                        move || {
                            if spin_token_for_timeout.get() != token {
                                return;
                            }
                            spinner_to_stop.set_spinning(false);
                            spinner_to_stop.set_opacity(0.0);
                            icon_to_reset.set_opacity(1.0);
                            card_to_reset.set_cursor_from_name(Some("pointer"));
                        },
                    );
                    if let Some(f) = launch_handler.borrow().as_ref() {
                        f(&app);
                    }
                    return;
                }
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

        if !query.is_empty() && shown_count == 0 {
            self.stack.set_visible_child_name("empty");
        } else {
            self.stack.set_visible_child_name("grid");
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
            self.description
                .set_attributes(None::<&gtk::pango::AttrList>);
            self.description.remove_css_class("dim-label");
        }
    }

    pub fn set_editable(&self, editable: bool) {
        self.edit_button.set_visible(editable);
    }
}

fn matches_query(app: &App, query: &str) -> bool {
    app.display_name().to_lowercase().contains(query)
        || app.url().to_lowercase().contains(query)
        || app.start_url().to_lowercase().contains(query)
        || app.description().to_lowercase().contains(query)
        || app
            .categories()
            .iter()
            .any(|c| c.to_lowercase().contains(query))
        || app
            .keywords()
            .iter()
            .any(|k| k.to_lowercase().contains(query))
}

fn card(app: &App) -> (gtk::Box, gtk::Image, gtk::Spinner) {
    let app_icon = format!("FFPWA-{}", app.ulid);
    let icon_name = first_icon(&[
        app_icon.as_str(),
        "applications-internet-symbolic",
        "web-browser-symbolic",
    ]);
    let icon = gtk::Image::builder()
        .icon_name(icon_name)
        .pixel_size(48)
        .valign(gtk::Align::Center)
        .build();

    let spinner = gtk::Spinner::builder()
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .width_request(32)
        .height_request(32)
        .opacity(0.0)
        .build();
    let icon_overlay = gtk::Overlay::builder().child(&icon).build();
    icon_overlay.add_overlay(&spinner);

    let name = gtk::Label::builder()
        .label(app.display_name())
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .max_width_chars(20)
        .css_classes(["heading"])
        .build();

    let url = gtk::Label::builder()
        .label(app.url())
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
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
    icon_overlay.set_margin_start(14);
    text.set_margin_end(30);
    card.append(&icon_overlay);
    card.append(&text);
    (card, icon, spinner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        serde_json::from_value(serde_json::json!({
            "ulid": "abc",
            "profile": "p",
            "config": {
                "name": "Example App",
                "document_url": "https://example.com",
                "description": "An example",
                "categories": ["News"],
                "keywords": ["weather"]
            }
        }))
        .unwrap()
    }

    #[test]
    fn matches_query_checks_all_searchable_fields() {
        let app = app();
        assert!(matches_query(&app, "example"));
        assert!(matches_query(&app, "news"));
        assert!(matches_query(&app, "weather"));
        assert!(matches_query(&app, "an example"));
        assert!(!matches_query(&app, "missing"));
    }
}
