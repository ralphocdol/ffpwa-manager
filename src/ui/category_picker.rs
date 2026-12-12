use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

#[rustfmt::skip]
pub const PICKER_CATEGORIES: &[&str] = &[
    "audio-video", "music", "video", "development",
    "education", "game", "graphics", "network",
    "office", "utility", "system", "security",
    "chat", "social", "email", "calendar",
    "finance", "news", "science", "entertainment",
    "fitness", "book",
];

pub struct TagPicker {
    pub row: adw::ActionRow,
    selected: Rc<RefCell<Vec<String>>>,
}

fn summary(selected: &[String]) -> String {
    if selected.is_empty() {
        "None".to_string()
    } else {
        selected.join(", ")
    }
}

fn rebuild(
    list: &gtk::ListBox,
    search: &gtk::SearchEntry,
    selected: &Rc<RefCell<Vec<String>>>,
    refresh: &Rc<dyn Fn()>,
    options: &[String],
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }

    let raw = search.text().trim().to_string();
    let query = raw.to_lowercase();
    let names: Vec<String> = selected.borrow().clone();

    let mut entries: Vec<String> = Vec::new();
    if options.is_empty() {
        entries.extend(names.iter().cloned());
    } else {
        for o in options {
            if !entries.contains(o) {
                entries.push(o.clone());
            }
        }
        for n in &names {
            if !entries.iter().any(|o| o.eq_ignore_ascii_case(n)) {
                entries.push(n.clone());
            }
        }
    }

    for name in entries
        .iter()
        .filter(|n| query.is_empty() || n.to_lowercase().contains(&query))
    {
        let is_selected = names.iter().any(|n| n.eq_ignore_ascii_case(name));
        let check = gtk::CheckButton::builder()
            .label(name.as_str())
            .active(is_selected)
            .hexpand(true)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(8)
            .margin_end(8)
            .build();
        check.connect_toggled({
            let selected = Rc::clone(selected);
            let refresh = Rc::clone(refresh);
            let name = name.clone();
            move |c| {
                {
                    let mut s = selected.borrow_mut();
                    if c.is_active() {
                        if !s.contains(&name) {
                            s.push(name.clone());
                        }
                    } else {
                        s.retain(|x| x != &name);
                    }
                }
                refresh();
            }
        });
        list.append(&check);
    }

    if options.is_empty() && names.is_empty() && raw.is_empty() {
        list.append(
            &gtk::Label::builder()
                .label("Type a name, then press Enter")
                .css_classes(["dim-label"])
                .margin_top(12)
                .margin_bottom(12)
                .build(),
        );
    }

    let exists = names.iter().any(|n| n.eq_ignore_ascii_case(&raw));
    if !raw.is_empty() && !exists {
        let add = gtk::Button::builder()
            .label(format!("Add “{raw}”"))
            .css_classes(["flat"])
            .build();
        add.connect_clicked({
            let list = list.clone();
            let search = search.clone();
            let selected = Rc::clone(selected);
            let refresh = Rc::clone(refresh);
            let options = options.to_vec();
            move |_| {
                selected.borrow_mut().push(raw.clone());
                refresh();
                search.set_text("");
                rebuild(&list, &search, &selected, &refresh, &options);
            }
        });
        list.append(&add);
    }
}

impl TagPicker {
    pub fn new(title: &str, initial: Vec<String>, options: Vec<String>) -> Self {
        let selected = Rc::new(RefCell::new(initial));

        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(summary(&selected.borrow()))
            .subtitle_lines(1)
            .build();

        let refresh: Rc<dyn Fn()> = Rc::new({
            let row = row.clone();
            let selected = Rc::clone(&selected);
            move || row.set_subtitle(&summary(&selected.borrow()))
        });

        let search = gtk::SearchEntry::builder()
            .placeholder_text("Type to add…")
            .build();
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .height_request(200)
            .child(&list)
            .build();

        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .margin_end(6)
            .width_request(280)
            .build();
        body.append(&search);
        body.append(&scroll);

        let popover = gtk::Popover::builder().child(&body).build();
        let button = gtk::MenuButton::builder()
            .icon_name("pan-down-symbolic")
            .popover(&popover)
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        row.add_suffix(&button);
        row.set_activatable_widget(Some(&button));

        rebuild(&list, &search, &selected, &refresh, &options);

        search.connect_search_changed({
            let list = list.clone();
            let selected = Rc::clone(&selected);
            let refresh = Rc::clone(&refresh);
            let options = options.clone();
            move |s| rebuild(&list, s, &selected, &refresh, &options)
        });
        // Enter adds the typed text
        search.connect_activate({
            let list = list.clone();
            let selected = Rc::clone(&selected);
            let refresh = Rc::clone(&refresh);
            let options = options.clone();
            move |s| {
                let text = s.text().trim().to_string();
                let known = selected
                    .borrow()
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case(&text));
                if !text.is_empty() && !known {
                    selected.borrow_mut().push(text);
                    refresh();
                }
                s.set_text("");
                rebuild(&list, s, &selected, &refresh, &options);
            }
        });
        popover.connect_show({
            let list = list.clone();
            let search = search.clone();
            let selected = Rc::clone(&selected);
            let refresh = Rc::clone(&refresh);
            let options = options.clone();
            move |_| rebuild(&list, &search, &selected, &refresh, &options)
        });
        popover.connect_closed({
            let search = search.clone();
            move |_| search.set_text("")
        });

        Self { row, selected }
    }

    pub fn values(&self) -> Vec<String> {
        self.selected.borrow().clone()
    }

    pub fn set_values(&self, values: Vec<String>) {
        *self.selected.borrow_mut() = values;
        self.row.set_subtitle(&summary(&self.selected.borrow()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_lists_selected_categories() {
        assert_eq!(summary(&[]), "None");
        assert_eq!(summary(&["news".to_string()]), "news");
        assert_eq!(
            summary(&["news".to_string(), "blog".to_string()]),
            "news, blog"
        );
    }

    #[test]
    fn known_categories_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for c in KNOWN_CATEGORIES {
            assert!(seen.insert(*c), "duplicate category: {c}");
        }
        assert!(!KNOWN_CATEGORIES.is_empty());
    }
}
