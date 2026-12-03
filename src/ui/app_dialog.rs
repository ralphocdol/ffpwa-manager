use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::connector::{self, SiteInstall, SiteUpdate};
use crate::detect::{self, Detected};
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

pub enum Target<'a> {
    Edit { app: &'a App, profile_name: &'a str },
    Add {
        profiles: Vec<(String, String)>,
        preselect: Option<String>,
    },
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
}

impl Form {
    fn new(app: Option<&App>) -> Self {
        // When adding, blank optional fields fall back to the manifest
        let optional = if app.is_some() { "" } else { " (optional)" };
        Self {
            name_row: entry(
                if app.is_some() { "Name" } else { "Name (required)" },
                &app.map(|a| a.display_name()).unwrap_or_default(),
            ),
            desc_row: entry("Description", &app.map(|a| a.description()).unwrap_or_default()),
            cats: TagPicker::new("Categories", app.map(|a| a.categories()).unwrap_or_default()),
            keys: TagPicker::new("Keywords", app.map(|a| a.keywords()).unwrap_or_default()),
            start_row: entry(
                &format!("Start URL{optional}"),
                &app.map(|a| a.start_url()).unwrap_or_default(),
            ),
            icon_row: entry(
                &format!("Icon URL{optional}"),
                &app.map(|a| a.icon_url()).unwrap_or_default(),
            ),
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
        }
    }
}

/// Widgets that only exist when adding
struct AddForm {
    url_row: adw::EntryRow,
    detect_btn: gtk::Button,
    manifest_row: adw::EntryRow,
    profile_row: adw::ComboRow,
    new_profile_row: adw::EntryRow,
    profiles: Vec<(String, String)>,
    /// Position of "+ New Profile" in the picker (always first)
    new_index: u32,
}

impl AddForm {
    fn new(profiles: Vec<(String, String)>, preselect: Option<String>) -> Self {
        let url_row = entry("Website address", "");
        let detect_btn = gtk::Button::builder()
            .icon_name("system-search-symbolic")
            .tooltip_text("Detect manifest")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        url_row.add_suffix(&detect_btn);

        let manifest_row = entry("Manifest URL", "");

        // "+ New Profile" first, then the existing profiles
        let mut labels: Vec<&str> = vec!["+ New Profile"];
        labels.extend(profiles.iter().map(|(_, n)| n.as_str()));
        let new_index = 0u32;
        let profile_row = adw::ComboRow::builder()
            .title("Profile")
            .model(&gtk::StringList::new(&labels))
            .build();

        // New profile unless we were opened from a specific profile
        let start = preselect
            .and_then(|id| profiles.iter().position(|(u, _)| *u == id))
            .map(|i| i as u32 + 1)
            .unwrap_or(new_index);
        profile_row.set_selected(start);

        let new_profile_row = entry("New profile name", "");
        new_profile_row.set_visible(profile_row.selected() == new_index);
        profile_row.connect_selected_notify({
            let new_profile_row = new_profile_row.clone();
            move |row| new_profile_row.set_visible(row.selected() == new_index)
        });

        Self {
            url_row,
            detect_btn,
            manifest_row,
            profile_row,
            new_profile_row,
            profiles,
            new_index,
        }
    }

    fn site_group(&self) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::new();
        group.add(&self.url_row);
        group.add(&self.manifest_row);
        group
    }

    fn profile_group(&self) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::new();
        group.add(&self.profile_row);
        group.add(&self.new_profile_row);
        group
    }
}

/// Edit only: read-only ID with a copy button, and the profile it belongs to
fn edit_info_group(app: &App, profile_name: &str) -> adw::PreferencesGroup {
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
        Target::Add { profiles, preselect } => (None, "", Some((profiles, preselect))),
    };

    let form = Rc::new(Form::new(edit_app));
    let add = add_args.map(|(profiles, preselect)| AddForm::new(profiles, preselect));

    let details = adw::PreferencesGroup::new();
    details.add(&form.name_row);
    details.add(&form.desc_row);
    details.add(&form.cats.row);
    details.add(&form.keys.row);

    let links = adw::PreferencesGroup::new();
    links.add(&form.start_row);
    links.add(&form.icon_row);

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
    left.append(&details);
    left.append(&links);

    let right = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build();
    match (edit_app, &add) {
        (Some(app), _) => right.append(&edit_info_group(app, profile_name)),
        (None, Some(add)) => right.append(&add.profile_group()),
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

    let banner = adw::Banner::builder().use_markup(false).build();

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
        .title(if edit_app.is_some() { "Edit Web App" } else { "New Web App" })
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
        (None, Some(add)) => wire_add(&dialog, &header, &banner, &form, add, on_done),
        _ => {}
    }

    dialog.present(Some(parent));
}

fn wire_edit(
    dialog: &adw::Dialog,
    header: &adw::HeaderBar,
    banner: &adw::Banner,
    form: &Rc<Form>,
    app: &App,
    on_done: Rc<dyn Fn(String)>,
) {
    let manifest_cats = app.manifest_categories();
    let manifest_keys = app.manifest_keywords();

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
    header.pack_end(&apply);

    // Launch the web app without leaving the dialog
    let launch_btn = gtk::Button::builder()
        .icon_name("external-link-symbolic")
        .tooltip_text("Launch web app")
        .css_classes(["raised"])
        .build();
    header.pack_end(&launch_btn);
    launch_btn.connect_clicked({
        let banner = banner.clone();
        let id = app.ulid.clone();
        move |btn| {
            banner.set_revealed(false);
            btn.set_sensitive(false);

            let btn = btn.clone();
            let banner = banner.clone();
            let id = id.clone();
            adw::glib::spawn_future_local(async move {
                let result =
                    adw::gio::spawn_blocking(move || connector::launch_site(&id)).await;

                let mut delay = 2;
                match result {
                    Ok(Ok(())) => {}
                    other => {
                        let message = match other {
                            Ok(Err(e)) => e,
                            _ => "The launch task failed unexpectedly".to_string(),
                        };
                        banner.set_title(&message);
                        banner.set_button_label(None);
                        banner.set_revealed(true);
                        delay = 5;
                    }
                }

                adw::glib::timeout_add_seconds_local_once(delay, move || {
                    btn.set_sensitive(true);
                });
            });
        }
    });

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
    dialog.insert_action_group("save", Some(&group));

    // Delete: the trash button opens a small popover that asks for confirmation
    let confirm = gtk::Button::builder()
        .label("Delete")
        .css_classes(["destructive-action"])
        .build();
    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    body.append(
        &gtk::Label::builder()
            .label("Delete this web app?")
            .css_classes(["heading"])
            .build(),
    );
    body.append(
        &gtk::Label::builder()
            .label("Its browser data stays in the profile.")
            .css_classes(["dim-label"])
            .wrap(true)
            .max_width_chars(28)
            .build(),
    );
    body.append(&confirm);
    let popover = gtk::Popover::builder().child(&body).build();
    let delete_btn = gtk::MenuButton::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text("Delete web app")
        .popover(&popover)
        .css_classes(["raised", "destructive-action"])
        .build();
    header.pack_start(&delete_btn);

    confirm.connect_clicked({
        let popover = popover.clone();
        let delete_btn = delete_btn.clone();
        let apply = apply.clone();
        let banner = banner.clone();
        let dialog = dialog.clone();
        let on_done = Rc::clone(&on_done);
        let id = app.ulid.clone();
        let profile = app.profile.clone();
        move |_| {
            popover.popdown();
            banner.set_revealed(false);
            delete_btn.set_sensitive(false);
            apply.set_sensitive(false);

            let delete_btn = delete_btn.clone();
            let apply = apply.clone();
            let banner = banner.clone();
            let dialog = dialog.clone();
            let on_done = Rc::clone(&on_done);
            let id = id.clone();
            let profile = profile.clone();
            adw::glib::spawn_future_local(async move {
                let result =
                    adw::gio::spawn_blocking(move || connector::uninstall_site(&id)).await;

                match result {
                    Ok(Ok(())) => {
                        dialog.close();
                        on_done(profile);
                    }
                    other => {
                        delete_btn.set_sensitive(true);
                        apply.set_sensitive(true);
                        let message = match other {
                            Ok(Err(e)) => e,
                            _ => "The delete task failed unexpectedly".to_string(),
                        };
                        banner.set_title(&message);
                        banner.set_button_label(None);
                        banner.set_revealed(true);
                    }
                }
            });
        }
    });

    // skip_refresh = true is the "Save without refresh" retry
    let id = app.ulid.clone();
    let profile = app.profile.clone();
    let do_save: Rc<dyn Fn(bool)> = Rc::new({
        let form = Rc::clone(form);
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
                name: opt(&form.name_row.text()),
                description: opt(&form.desc_row.text()),
                start_url: opt(&form.start_row.text()),
                icon_url: opt(&form.icon_row.text()),
                categories: custom_or_none(form.cats.values(), &manifest_cats),
                keywords: custom_or_none(form.keys.values(), &manifest_keys),
                launch_on_login: form.login_row.is_active(),
                launch_on_browser: form.browser_row.is_active(),
                update_manifest: m.manifest,
                update_icons: m.icons,
            };
            let refreshing = m.manifest || m.icons;

            banner.set_revealed(false);
            apply.set_label("Applying...");
            apply.set_sensitive(false);

            let apply = apply.clone();
            let banner = banner.clone();
            let on_done = Rc::clone(&on_done);
            let profile = profile.clone();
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
                        on_done(profile);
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
}

fn wire_add(
    dialog: &adw::Dialog,
    header: &adw::HeaderBar,
    banner: &adw::Banner,
    form: &Rc<Form>,
    add: AddForm,
    on_done: Rc<dyn Fn(String)>,
) {
    let AddForm {
        url_row,
        detect_btn,
        manifest_row,
        profile_row,
        new_profile_row,
        profiles,
        new_index,
    } = add;

    let install = gtk::Button::builder()
        .label("Install")
        .css_classes(["suggested-action"])
        .sensitive(false)
        .build();
    header.pack_end(&install);

    // Install needs a manifest URL (typed or detected) and a name
    let update_install: Rc<dyn Fn()> = Rc::new({
        let install = install.clone();
        let manifest_row = manifest_row.clone();
        let form = Rc::clone(form);
        move || {
            install.set_sensitive(
                !manifest_row.text().trim().is_empty() && !form.name_row.text().trim().is_empty(),
            );
        }
    });
    manifest_row.connect_changed({
        let update_install = Rc::clone(&update_install);
        move |_| update_install()
    });
    form.name_row.connect_changed({
        let update_install = Rc::clone(&update_install);
        move |_| update_install()
    });

    // The new profile's name follows the web app's name until it's edited by hand
    let syncing = Rc::new(Cell::new(false));
    let touched = Rc::new(Cell::new(false));
    new_profile_row.connect_changed({
        let syncing = Rc::clone(&syncing);
        let touched = Rc::clone(&touched);
        move |_| {
            if !syncing.get() {
                touched.set(true);
            }
        }
    });
    form.name_row.connect_changed({
        let new_profile_row = new_profile_row.clone();
        move |row| {
            if !touched.get() {
                syncing.set(true);
                new_profile_row.set_text(&row.text());
                syncing.set(false);
            }
        }
    });

    // What the last Detect found; only trusted while the manifest field still matches it
    let detected: Rc<RefCell<Option<Detected>>> = Rc::new(RefCell::new(None));
    // Set if the new profile was created but the install then failed, so a retry reuses it
    let created: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    let run_detect: Rc<dyn Fn()> = Rc::new({
        let url_row = url_row.clone();
        let manifest_row = manifest_row.clone();
        let detect_btn = detect_btn.clone();
        let banner = banner.clone();
        let form = Rc::clone(form);
        let detected = Rc::clone(&detected);
        move || {
            let input = url_row.text().to_string();
            banner.set_revealed(false);
            detect_btn.set_sensitive(false);

            let manifest_row = manifest_row.clone();
            let detect_btn = detect_btn.clone();
            let banner = banner.clone();
            let form = Rc::clone(&form);
            let detected = Rc::clone(&detected);
            adw::glib::spawn_future_local(async move {
                let result = adw::gio::spawn_blocking(move || detect::detect(&input)).await;
                detect_btn.set_sensitive(true);

                match result {
                    Ok(Ok(found)) => {
                        manifest_row.set_text(&found.manifest_url);
                        form.name_row.set_text(
                            found
                                .name
                                .as_deref()
                                .or(found.fallback_name.as_deref())
                                .unwrap_or_default(),
                        );
                        form.desc_row.set_text(
                            found
                                .description
                                .as_deref()
                                .or(found.fallback_description.as_deref())
                                .unwrap_or_default(),
                        );
                        form.cats.set_values(found.categories.clone());
                        form.keys.set_values(found.keywords.clone());
                        *detected.borrow_mut() = Some(found);
                    }
                    Ok(Err(e)) => {
                        banner.set_title(&e);
                        banner.set_revealed(true);
                    }
                    Err(_) => {
                        banner.set_title("Detection failed unexpectedly");
                        banner.set_revealed(true);
                    }
                }
            });
        }
    });

    detect_btn.connect_clicked({
        let run_detect = Rc::clone(&run_detect);
        move |_| run_detect()
    });
    url_row.connect_entry_activated({
        let run_detect = Rc::clone(&run_detect);
        move |_| run_detect()
    });

    install.connect_clicked({
        let install = install.clone();
        let banner = banner.clone();
        let dialog = dialog.clone();
        let form = Rc::clone(form);
        let manifest_row = manifest_row.clone();
        let profile_row = profile_row.clone();
        let new_profile_row = new_profile_row.clone();
        let detected = Rc::clone(&detected);
        let created = Rc::clone(&created);
        move |_| {
            let manifest_url = manifest_row.text().trim().to_string();
            let found = detected
                .borrow()
                .clone()
                .filter(|d| d.manifest_url == manifest_url);

            let new_name = if profile_row.selected() == new_index {
                match opt(&new_profile_row.text()) {
                    Some(n) => Some(n),
                    None => {
                        banner.set_title("Enter a name for the new profile");
                        banner.set_revealed(true);
                        return;
                    }
                }
            } else {
                None
            };
            // "+ New Profile" is entry 0, so existing profiles are shifted by one
            let existing = (profile_row.selected() as usize)
                .checked_sub(1)
                .and_then(|i| profiles.get(i))
                .map(|(u, _)| u.clone());
            let reuse = created.borrow().clone();

            // Values identical to the manifest's are sent as null, like the extension
            let name = opt(&form.name_row.text())
                .filter(|n| found.as_ref().and_then(|f| f.name.as_ref()) != Some(n));
            let description = opt(&form.desc_row.text())
                .filter(|d| found.as_ref().and_then(|f| f.description.as_ref()) != Some(d));
            let manifest_cats: &[String] = found
                .as_ref()
                .map(|f| f.categories.as_slice())
                .unwrap_or(&[]);
            let manifest_keys: &[String] = found
                .as_ref()
                .map(|f| f.keywords.as_slice())
                .unwrap_or(&[]);

            let params = SiteInstall {
                manifest_url,
                document_url: found.as_ref().map(|f| f.document_url.clone()),
                name,
                description,
                start_url: opt(&form.start_row.text()),
                icon_url: opt(&form.icon_row.text()),
                categories: custom_or_none(form.cats.values(), manifest_cats),
                keywords: custom_or_none(form.keys.values(), manifest_keys),
                profile: String::new(), // filled in below
                launch_on_login: form.login_row.is_active(),
                launch_on_browser: form.browser_row.is_active(),
            };

            banner.set_revealed(false);
            install.set_sensitive(false);
            install.set_label("Installing...");

            let install = install.clone();
            let banner = banner.clone();
            let dialog = dialog.clone();
            let created = Rc::clone(&created);
            let on_done = Rc::clone(&on_done);
            adw::glib::spawn_future_local(async move {
                let result = adw::gio::spawn_blocking(
                    move || -> Result<String, (Option<String>, String)> {
                        let (profile, just_created) = match (new_name, reuse) {
                            (Some(_), Some(id)) => (id, false),
                            (Some(n), None) => (
                                connector::create_profile(Some(n), None)
                                    .map_err(|e| (None, e))?,
                                true,
                            ),
                            (None, _) => (existing.unwrap_or_default(), false),
                        };
                        connector::install_site(SiteInstall {
                            profile: profile.clone(),
                            ..params
                        })
                        .map(|_| profile.clone())
                        .map_err(|e| (just_created.then_some(profile), e))
                    },
                )
                .await;

                install.set_sensitive(true);
                install.set_label("Install");

                match result {
                    Ok(Ok(profile)) => {
                        dialog.close();
                        on_done(profile);
                    }
                    Ok(Err((made, e))) => {
                        let message = if let Some(id) = made {
                            *created.borrow_mut() = Some(id);
                            format!("{e} (the new profile was created; retrying will reuse it)")
                        } else {
                            e
                        };
                        banner.set_title(&message);
                        banner.set_revealed(true);
                    }
                    Err(_) => {
                        banner.set_title("The install task failed unexpectedly");
                        banner.set_revealed(true);
                    }
                }
            });
        }
    });
}