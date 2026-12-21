use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone)]
pub struct Sidebar {
    pub page: adw::ToolbarView,
    pub list: gtk::ListBox,
    selected_index: Rc<Cell<i32>>,
    on_selected: Rc<RefCell<Option<Box<dyn Fn(i32)>>>>,
}

impl Sidebar {
    pub fn new() -> Self {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        list.add_css_class("navigation-sidebar");

        let toolbar = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        header.set_show_title(false);
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&gtk::ScrolledWindow::builder().child(&list).build()));

        let sidebar = Self {
            page: toolbar,
            list,
            selected_index: Rc::new(Cell::new(0)),
            on_selected: Rc::new(RefCell::new(None)),
        };

        sidebar.list.connect_row_activated({
            let sidebar = sidebar.clone();
            move |_, row| sidebar.select_row_at(row.index())
        });

        sidebar
    }

    pub fn connect_selected(&self, f: impl Fn(i32) + 'static) {
        *self.on_selected.borrow_mut() = Some(Box::new(f));
    }

    pub fn selected_index(&self) -> i32 {
        self.selected_index.get()
    }

    pub fn select_row_at(&self, index: i32) {
        if self.list.row_at_index(index).is_none() {
            return;
        }

        let mut i = 0;
        while let Some(row) = self.list.row_at_index(i) {
            if i == index {
                row.set_state_flags(gtk::StateFlags::SELECTED, false);
            } else {
                row.unset_state_flags(gtk::StateFlags::SELECTED);
            }
            i += 1;
        }

        self.selected_index.set(index);
        if let Some(f) = self.on_selected.borrow().as_ref() {
            f(index);
        }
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

            let row = gtk::ListBoxRow::builder()
                .activatable(true)
                .child(&row_box)
                .build();
            if !description.is_empty() {
                row.set_tooltip_text(Some(&format!("{name}\n{description}")));
            }
            self.list.append(&row);
        }
    }
}
