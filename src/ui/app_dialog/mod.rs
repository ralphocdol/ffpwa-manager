mod add;
mod edit;
mod icon;

use adw::glib;
use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::profiles::App;
use crate::ui::category_picker::{KNOWN_CATEGORIES, TagPicker};
use crate::ui::util::first_icon;

use add::{AddForm, wire_add};
use edit::wire_edit;
use icon::{ICON_SIZE, Preview, wire_icon_embed_button, wire_icon_field, wire_icon_file_button};

fn opt(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

// Mirrors the extension: values identical to the manifest's are sent as null
fn custom_or_none(values: Vec<String>, manifest: &[String]) -> Option<Vec<String>> {
    if values.is_empty() || values == manifest {
        None
    } else {
        Some(values)
    }
}

fn entry(title: &str, text: &str) -> adw::EntryRow {
    let row = adw::EntryRow::builder().title(title).build();
    row.set_text(text);
    row
}

fn switch(title: &str, subtitle: &str, active: bool) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .build();
    row.set_active(active);
    row
}

pub enum Target<'a> {
    Edit { app: &'a App, profile_name: &'a str },
    Add { profiles: Vec<(String, String)> },
}

/// Fields shared by add and edit
struct Form {
    name_row: adw::EntryRow,
    desc_row: adw::EntryRow,
    cats: TagPicker,
    keys: TagPicker,
    start_row: adw::EntryRow,
    icon_row: adw::EntryRow,
    login_row: adw::SwitchRow,
    browser_row: adw::SwitchRow,
    icon_file_btn: gtk::Button,
    icon_clear_btn: gtk::Button,
    icon_embed_btn: gtk::Button,
    icon_data: RefCell<Option<String>>,
}

impl Form {
    fn new(app: Option<&App>) -> Self {
        let saved_icon = app.map(|a| a.icon_url()).unwrap_or_default();
        let icon_is_data = saved_icon.starts_with("data:");

        #[rustfmt::skip]
        let icon_row = entry(
            "Icon URL Override",
            if icon_is_data { "" } else { saved_icon.as_str() },
        );

        // Both buttons live in this row, next to each other
        let icon_clear_btn = gtk::Button::builder()
            .icon_name(first_icon(&[
                "edit-clear-symbolic",
                "edit-delete-symbolic",
                "window-close-symbolic",
            ]))
            .tooltip_text("Remove the embedded image")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .visible(false)
            .build();
        icon_row.add_suffix(&icon_clear_btn);

        // For a web address: download it and embed a square PNG instead
        let icon_embed_btn = gtk::Button::builder()
            .icon_name(first_icon(&[
                "folder-download-symbolic",
                "document-save-symbolic",
                "go-down-symbolic",
            ]))
            .tooltip_text(format!(
                "Download it and embed it as a {ICON_SIZE}×{ICON_SIZE} PNG"
            ))
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .visible(false)
            .build();
        icon_row.add_suffix(&icon_embed_btn);

        let icon_file_btn = gtk::Button::builder()
            .icon_name(first_icon(&[
                "image-x-generic-symbolic",
                "insert-image-symbolic",
                "document-new-symbolic",
            ]))
            .tooltip_text("Use an embedded image")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        icon_row.add_suffix(&icon_file_btn);

        #[rustfmt::skip]
        let form = Self {
            name_row: entry(
                if app.is_some() { "Name" } else { "Name (required)" },
                &app.map(|a| a.display_name()).unwrap_or_default(),
            ),
            desc_row: entry("Description", &app.map(|a| a.description()).unwrap_or_default()),
            cats: TagPicker::new(
                "Categories",
                app.map(|a| a.categories()).unwrap_or_default(),
                KNOWN_CATEGORIES.iter().map(|s| s.to_string()).collect(),
            ),
            keys: TagPicker::new(
                "Keywords",
                app.map(|a| a.keywords()).unwrap_or_default(),
                Vec::new(),
            ),
            start_row: entry(
                "Start URL",
                &app.map(|a| a.start_url()).unwrap_or_default(),
            ),
            icon_row,
            login_row: switch(
                "Launch on system login",
                "Start this web app when you log in",
                app.is_some_and(|a| a.launch_on_login()),
            ),
            browser_row: switch(
                "Launch on browser launch",
                "Start this web app when the browser starts",
                app.is_some_and(|a| a.launch_on_browser()),
            ),
            icon_file_btn,
            icon_embed_btn,
            icon_clear_btn,
            icon_data: RefCell::new(None),
        };

        if icon_is_data {
            form.set_icon_data(saved_icon);
        }
        form
    }

    /// The icon URL as it should be sent: the stored data: URI, or what is typed
    fn icon_url(&self) -> String {
        match &*self.icon_data.borrow() {
            Some(uri) => uri.clone(),
            None => self.icon_row.text().trim().to_string(),
        }
    }

    /// Use an embedded image: remember the data: URI, show a short placeholder and lock the field
    fn set_icon_data(&self, uri: String) {
        let kb = uri.len() / 1024;
        *self.icon_data.borrow_mut() = Some(uri);
        self.icon_row.set_text(&format!("Embedded image ({kb} KB)"));
        self.icon_row.set_editable(false);
        self.icon_clear_btn.set_visible(true);
    }

    /// Back to a normal, editable, empty field
    fn clear_icon(&self) {
        *self.icon_data.borrow_mut() = None;
        self.icon_row.set_editable(true);
        self.icon_clear_btn.set_visible(false);
        self.icon_row.set_text("");
    }
}

/// Edit only: read-only ID with a copy button, and the profile it belongs to
fn edit_info_group(app: &App, profile_name: &str) -> adw::PreferencesGroup {
    let id_row = adw::ActionRow::builder()
        .title("Web App ID")
        .subtitle(app.ulid.as_str())
        .subtitle_selectable(true)
        .css_classes(["property"])
        .build();
    let copy = gtk::Button::builder()
        .icon_name(first_icon(&[
            "edit-copy-symbolic",
            "edit-select-all-symbolic",
        ]))
        .tooltip_text("Copy ID")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let ulid = app.ulid.clone();
    copy.connect_clicked(move |btn| {
        btn.clipboard().set_text(&ulid);
        btn.set_icon_name(first_icon(&[
            "object-select-symbolic",
            "emblem-ok-symbolic",
        ]));
        let btn = btn.clone();
        glib::timeout_add_seconds_local_once(1, move || {
            btn.set_icon_name(first_icon(&[
                "edit-copy-symbolic",
                "edit-select-all-symbolic",
            ]));
        });
    });
    id_row.add_suffix(&copy);

    let profile_row = adw::ActionRow::builder()
        .title("Profile")
        .subtitle(profile_name)
        .css_classes(["property"])
        .build();

    let group = adw::PreferencesGroup::new();
    group.add(&id_row);
    group.add(&profile_row);
    group
}

/// `on_done` receives the ulid of the profile the web app belongs to.
pub fn present(
    parent: &impl IsA<gtk::Widget>,
    target: Target<'_>,
    on_done: impl Fn(String) + 'static,
) {
    let on_done: Rc<dyn Fn(String)> = Rc::new(on_done);

    let (edit_app, profile_name, add_args) = match target {
        Target::Edit { app, profile_name } => (Some(app), profile_name, None),
        Target::Add { profiles } => (None, "", Some(profiles)),
    };

    let form = Rc::new(Form::new(edit_app));
    let add = add_args.map(AddForm::new);
    wire_icon_field(&form);

    let links = adw::PreferencesGroup::new();
    links.add(&form.start_row);
    links.add(&form.icon_row);

    let banner = adw::Banner::builder().use_markup(false).build();
    let preview = Preview::new(edit_app, &form, add.as_ref().map(|a| &a.url_row), &banner);

    let details = adw::PreferencesGroup::new();
    details.add(&form.name_row);
    details.add(&form.desc_row);
    details.add(&form.cats.row);
    details.add(&form.keys.row);

    let options = adw::PreferencesGroup::new();
    options.add(&form.login_row);
    options.add(&form.browser_row);

    // Two columns that stack when the dialog is narrow
    let left = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build();
    if let Some(add) = &add {
        left.append(&add.site_group());
    }
    left.append(&preview.root);
    left.append(&links);

    let right = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build();

    right.append(&details);
    match (edit_app, &add) {
        (Some(app), _) => left.append(&edit_info_group(app, profile_name)),
        (None, Some(add)) => left.append(&add.profile_group()),
        _ => {}
    }
    right.append(&options);

    let columns = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(18)
        .homogeneous(true)
        .margin_top(18)
        .margin_bottom(18)
        .margin_start(18)
        .margin_end(18)
        .build();
    columns.append(&left);
    columns.append(&right);

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&columns)
        .build();

    wire_icon_file_button(&form, &banner);
    wire_icon_embed_button(&form, &banner);

    let cancel = gtk::Button::with_label("Close");

    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    header.pack_start(&cancel);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.add_top_bar(&banner);
    toolbar.set_content(Some(&scroll));

    let dialog = adw::Dialog::builder()
        .title(if edit_app.is_some() {
            "Edit Web App"
        } else {
            "New Web App"
        })
        .content_width(860)
        .width_request(100)
        .height_request(100)
        .child(&toolbar)
        .build();

    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        600.0,
        adw::LengthUnit::Sp,
    ));
    narrow.add_setter(
        &columns,
        "orientation",
        Some(&gtk::Orientation::Vertical.to_value()),
    );
    narrow.add_setter(&columns, "homogeneous", Some(&false.to_value()));
    dialog.add_breakpoint(narrow);

    cancel.connect_clicked({
        let dialog = dialog.clone();
        move |_| {
            dialog.close();
        }
    });

    match (edit_app, add) {
        (Some(app), _) => wire_edit(&dialog, &header, &banner, &form, app, on_done),
        (None, Some(add)) => wire_add(&dialog, &header, &banner, &form, &preview, add, on_done),
        _ => {}
    }

    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_trims_and_drops_empty_values() {
        assert_eq!(opt("  hello ").as_deref(), Some("hello"));
        assert_eq!(opt("   "), None);
        assert_eq!(opt(""), None);
    }

    #[test]
    fn custom_values_are_only_kept_when_they_differ() {
        let manifest = vec!["news".to_string()];
        assert_eq!(custom_or_none(vec![], &manifest), None);
        assert_eq!(custom_or_none(manifest.clone(), &manifest), None);
        assert_eq!(
            custom_or_none(vec!["blog".to_string()], &manifest),
            Some(vec!["blog".to_string()])
        );
    }
}
