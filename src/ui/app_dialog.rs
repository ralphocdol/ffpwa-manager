use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;

use crate::connector::{self, SiteUpdate};
use crate::profiles::App;
use crate::ui::category_picker::TagPicker;

struct Mode {
    id: &'static str,
    short: &'static str,
    long: &'static str,
    manifest: bool,
    icons: bool,
}

static MODES: [Mode; 4] = [
    Mode { id: "all", short: "Apply & Refresh", long: "Apply and refresh manifest & icons", manifest: true, icons: true },
    Mode { id: "manifest", short: "Apply + Manifest", long: "Apply and refresh manifest only", manifest: true, icons: false },
    Mode { id: "icons", short: "Apply + Icons", long: "Apply and refresh icons only", manifest: false, icons: true },
    Mode { id: "none", short: "Apply", long: "Apply only (no refresh)", manifest: false, icons: false },
];

fn mode(id: &str) -> &'static Mode {
    MODES.iter().find(|m| m.id == id).unwrap_or(&MODES[0])
}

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

pub fn present(
    parent: &impl IsA<gtk::Widget>,
    app: &App,
    profile_name: &str,
    on_saved: impl Fn() + 'static,
) {
    let name_row = entry("Name", &app.display_name());
    let desc_row = entry("Description", &app.description());
    let cats = TagPicker::new("Categories", app.categories());
    let keys = TagPicker::new("Keywords", app.keywords());
    let manifest_cats = app.manifest_categories();
    let manifest_keys = app.manifest_keywords();
    let start_row = entry("Start URL", &app.start_url());
    let icon_row = entry("Icon URL", &app.icon_url());

    let details = adw::PreferencesGroup::new();
    details.add(&name_row);
    details.add(&desc_row);
    details.add(&cats.row);
    details.add(&keys.row);

    let links = adw::PreferencesGroup::new();
    links.add(&start_row);
    links.add(&icon_row);

    // Read-only ID with a copy button
    let id_row = adw::ActionRow::builder()
        .title("ID")
        .subtitle(app.ulid.as_str())
        .subtitle_selectable(true)
        .css_classes(["property"])
        .build();
    let copy = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text("Copy ID")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    let ulid = app.ulid.clone();
    copy.connect_clicked(move |btn| {
        btn.clipboard().set_text(&ulid);
        btn.set_icon_name("object-select-symbolic");
        let btn = btn.clone();
        adw::glib::timeout_add_seconds_local_once(1, move || {
            btn.set_icon_name("edit-copy-symbolic");
        });
    });
    id_row.add_suffix(&copy);

    let profile_row = adw::ActionRow::builder()
        .title("Profile")
        .subtitle(profile_name)
        .css_classes(["property"])
        .build();

    let info = adw::PreferencesGroup::new();
    info.add(&id_row);
    info.add(&profile_row);

    let login_row = switch(
        "Launch on system login",
        "Start this web app when you log in",
        app.launch_on_login(),
    );
    let browser_row = switch(
        "Launch on browser launch",
        "Start this web app when the browser starts",
        app.launch_on_browser(),
    );

    let options = adw::PreferencesGroup::new();
    options.add(&login_row);
    options.add(&browser_row);

    // Two columns that stack when the dialog is narrow
    let left = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build();
    left.append(&details);
    left.append(&links);

    let right = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build();
    right.append(&info);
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

    let banner = adw::Banner::builder().use_markup(false).build();

    // Split Apply button: the menu picks what Apply does
    let menu = adw::gio::Menu::new();
    for m in MODES.iter() {
        let item = adw::gio::MenuItem::new(Some(m.long), None);
        item.set_action_and_target_value(Some("save.mode"), Some(&m.id.to_variant()));
        menu.append_item(&item);
    }

    let apply = adw::SplitButton::builder()
        .label(mode("all").short)
        .menu_model(&menu)
        .css_classes(["suggested-action"])
        .build();

    let current = Rc::new(RefCell::new("all".to_string()));
    let action = adw::gio::SimpleAction::new_stateful(
        "mode",
        Some(adw::glib::VariantTy::STRING),
        &"all".to_variant(),
    );
    action.connect_activate({
        let current = Rc::clone(&current);
        let apply = apply.clone();
        move |action, param| {
            let Some(param) = param else { return };
            let Some(id) = param.get::<String>() else { return };
            action.set_state(param);
            apply.set_label(mode(&id).short);
            *current.borrow_mut() = id;
        }
    });
    let group = adw::gio::SimpleActionGroup::new();
    group.add_action(&action);

    let cancel = gtk::Button::with_label("Close");

    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .build();
    header.pack_start(&cancel);
    header.pack_end(&apply);

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.add_top_bar(&banner);
    toolbar.set_content(Some(&scroll));

    let dialog = adw::Dialog::builder()
        .title("Edit Web App")
        .content_width(860)
        .width_request(100)
        .height_request(100)
        .child(&toolbar)
        .build();
    dialog.insert_action_group("save", Some(&group));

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

    // skip_refresh = true is the "Save without refresh" retry
    let id = app.ulid.clone();
    let on_saved: Rc<dyn Fn()> = Rc::new(on_saved);
    let do_save: Rc<dyn Fn(bool)> = Rc::new({
        let apply = apply.clone();
        let banner = banner.clone();
        let action = action.clone();
        let current = Rc::clone(&current);
        move |skip_refresh| {
            if skip_refresh {
                action.activate(Some(&"none".to_variant()));
            }

            let m = mode(&current.borrow());
            let update = SiteUpdate {
                id: id.clone(),
                name: opt(&name_row.text()),
                description: opt(&desc_row.text()),
                start_url: opt(&start_row.text()),
                icon_url: opt(&icon_row.text()),
                categories: custom_or_none(cats.values(), &manifest_cats),
                keywords: custom_or_none(keys.values(), &manifest_keys),
                launch_on_login: login_row.is_active(),
                launch_on_browser: browser_row.is_active(),
                update_manifest: m.manifest,
                update_icons: m.icons,
            };
            let refreshing = m.manifest || m.icons;

            banner.set_revealed(false);
            apply.set_label("Applying...");
            apply.set_sensitive(false);

            let apply = apply.clone();
            let banner = banner.clone();
            let on_saved = Rc::clone(&on_saved);
            let current = Rc::clone(&current);
            adw::glib::spawn_future_local(async move {
                let result =
                    adw::gio::spawn_blocking(move || connector::update_site(update)).await;
                apply.set_sensitive(true);

                match result {
                    Ok(Ok(())) => {
                        apply.set_label("Applied!");
                        let apply = apply.clone();
                        adw::glib::timeout_add_seconds_local_once(2, move || {
                            apply.set_label(mode(&current.borrow()).short);
                        });
                        on_saved();
                    }
                    other => {
                        apply.set_label(mode(&current.borrow()).short);
                        let message = match other {
                            Ok(Err(e)) => e,
                            _ => "The save task failed unexpectedly".to_string(),
                        };
                        banner.set_title(&message);
                        banner.set_button_label(if refreshing {
                            Some("Save without refresh")
                        } else {
                            None
                        });
                        banner.set_revealed(true);
                    }
                }
            });
        }
    });

    apply.connect_clicked({
        let do_save = Rc::clone(&do_save);
        move |_| do_save(false)
    });
    banner.connect_button_clicked({
        let do_save = Rc::clone(&do_save);
        move |_| do_save(true)
    });

    dialog.present(Some(parent));
}