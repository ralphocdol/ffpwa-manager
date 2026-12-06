mod style;
mod connector;
mod profiles;
mod ui;
mod settings;
mod detect;

use adw::prelude::*;
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui::{content::Content, sidebar::Sidebar};

fn main() -> adw::glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("io.github.ralphocdol.ffpwamanager")
        .build();

    app.connect_activate(|app| {
        style::load_css();
        style::apply_text_scale(settings::get().text_scale_percent());
        let (profiles, apps) = profiles::load();
        let profiles = Rc::new(RefCell::new(profiles));
        let apps = Rc::new(RefCell::new(apps));

        let sidebar = Sidebar::new();
        let content = Content::new();

        let items_for = Rc::new({
            let profiles = Rc::clone(&profiles);
            let apps = Rc::clone(&apps);
            move || {
                let apps = apps.borrow();
                let mut items = vec![(
                    "All Apps".to_string(),
                    "Apps from every profile".to_string(),
                    apps.len(),
                )];
                items.extend(profiles.borrow().iter().map(|p| {
                    (
                        p.display_name(),
                        p.description(),
                        apps.iter().filter(|a| a.profile == p.ulid).count(),
                    )
                }));
                items
            }
        });
        sidebar.set_items(&items_for());

        // Re-read config.json, rebuild the sidebar, reselect a row
        let reload: Rc<dyn Fn(i32)> = Rc::new({
            let profiles = Rc::clone(&profiles);
            let apps = Rc::clone(&apps);
            let items_for = Rc::clone(&items_for);
            let sidebar = sidebar.clone();
            move |index| {
                let (p, a) = profiles::load();
                *profiles.borrow_mut() = p;
                *apps.borrow_mut() = a;
                sidebar.set_items(&items_for());
                sidebar.select_row_at(index);
            }
        });

        let selected: Rc<RefCell<Option<profiles::Profile>>> = Rc::new(RefCell::new(None));
        sidebar.connect_selected({
            let content = content.clone();
            let selected = Rc::clone(&selected);
            let profiles = Rc::clone(&profiles);
            let apps = Rc::clone(&apps);
            move |index| {
                let apps = apps.borrow();
                let profiles = profiles.borrow();
                let (title, description, shown): (String, String, Vec<&profiles::App>) =
                    match index {
                        0 => {
                            *selected.borrow_mut() = None;
                            content.set_editable(false);
                            (
                                "All Apps".to_string(),
                                "Apps from every profile".to_string(),
                                apps.iter().collect(),
                            )
                        }
                        i => {
                            let profile = &profiles[(i - 1) as usize];
                            *selected.borrow_mut() = Some(profile.clone());
                            content.set_editable(true);
                            (
                                profile.display_name(),
                                profile.description(),
                                apps.iter().filter(|a| a.profile == profile.ulid).collect(),
                            )
                        }
                    };
                content.set_header(&title, &description);
                content.show_apps(&shown);
            }
        });

        sidebar.select_row_at(0);

        let split = adw::OverlaySplitView::new();
        split.set_sidebar(Some(&sidebar.page));
        split.set_content(Some(&content.page));

        split
            .bind_property("show-sidebar", &content.sidebar_toggle, "active")
            .sync_create()
            .bidirectional()
            .build();

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("FFPWA Manager")
            .width_request(360)
            .default_width(1250)
            .default_height(710)
            .content(&split)
            .build();

        // Narrow window: the sidebar overlays the content instead of sitting beside it
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            700.0,
            adw::LengthUnit::Sp,
        ));
        narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(narrow);

        // Compact window: keep the sidebar collapsed and swap header search for a SearchBar
        let compact = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            550.0,
            adw::LengthUnit::Sp,
        ));
        compact.add_setter(&split, "collapsed", Some(&true.to_value()));
        compact.add_setter(&content.search_clamp, "visible", Some(&false.to_value()));
        compact.add_setter(&content.search_toggle, "visible", Some(&true.to_value()));
        compact.add_setter(&content.search_bar, "visible", Some(&true.to_value()));
        window.add_breakpoint(compact);

        // In overlay mode, picking a profile closes the sidebar again
        sidebar.list.connect_row_activated({
            let split = split.clone();
            move |_, _| {
                if split.is_collapsed() {
                    split.set_show_sidebar(false);
                }
            }
        });

        // F9 shows and hides the sidebar
        let toggle_sidebar = adw::gio::SimpleAction::new("toggle-sidebar", None);
        toggle_sidebar.connect_activate({
            let split = split.clone();
            move |_, _| split.set_show_sidebar(!split.shows_sidebar())
        });
        app.add_action(&toggle_sidebar);
        app.set_accels_for_action("app.toggle-sidebar", &["F9"]);

        // Ctrl+F focuses the search bar
        let focus_search = adw::gio::SimpleAction::new("focus-search", None);
        focus_search.connect_activate({
            let content = content.clone();
            move |_, _| {
                content.focus_search();
            }
        });
        app.add_action(&focus_search);
        app.set_accels_for_action("app.focus-search", &["<Primary>f"]);

        // Edit profile
        content.edit_button.connect_clicked({
            let selected = Rc::clone(&selected);
            let apps = Rc::clone(&apps);
            let reload = Rc::clone(&reload);
            let sidebar = sidebar.clone();
            let window = window.clone();
            move |_| {
                let Some(profile) = selected.borrow().clone() else { return };
                let index = sidebar.selected_index();
                let id = profile.ulid.clone();
                let app_count = apps
                    .borrow()
                    .iter()
                    .filter(|a| a.profile == profile.ulid)
                    .count();
                let reload_saved = Rc::clone(&reload);
                let reload_deleted = Rc::clone(&reload);

                ui::profile_dialog::present(
                    &window,
                    Some(&profile),
                    app_count,
                    move |name, description| {
                        let id = id.clone();
                        let reload = Rc::clone(&reload_saved);

                        adw::glib::spawn_future_local(async move {
                            let result = adw::gio::spawn_blocking(move || {
                                connector::update_profile(&id, name, description)
                            })
                            .await;

                            match result {
                                Ok(Ok(())) => reload(index),
                                Ok(Err(e)) => eprintln!("save failed: {e}"),
                                Err(_) => eprintln!("save task panicked"),
                            }
                        });
                    },
                    // The profile is gone (or cleared), so go back to "All Apps"
                    move || reload_deleted(0),
                );
            }
        });

        // Add web app
        let add_webapp = adw::gio::SimpleAction::new("add-webapp", None);
        add_webapp.connect_activate({
            let profiles = Rc::clone(&profiles);
            let reload = Rc::clone(&reload);
            let window = window.clone();
            move |_, _| {
                let list: Vec<(String, String)> = profiles
                    .borrow()
                    .iter()
                    .map(|p| (p.ulid.clone(), p.display_name()))
                    .collect();
                let reload = Rc::clone(&reload);

                ui::app_dialog::present(
                    &window,
                    ui::app_dialog::Target::Add { profiles: list },
                    move |profile| {
                      // Row 0 is "All Apps", profiles start at 1
                      let (loaded, _) = profiles::load();
                      let index = loaded
                          .iter()
                          .position(|p| p.ulid == profile)
                          .map(|i| i as i32 + 1)
                          .unwrap_or(0);
                      reload(index);
                    },
                );
            }
        });
        app.add_action(&add_webapp);

        // Add profile
        let add_profile = adw::gio::SimpleAction::new("add-profile", None);
        add_profile.connect_activate({
            let reload = Rc::clone(&reload);
            let window = window.clone();
            move |_, _| {
                let reload = Rc::clone(&reload);

                ui::profile_dialog::present(
                    &window,
                    None,
                    0,
                    move |name, description| {
                        let reload = Rc::clone(&reload);

                        adw::glib::spawn_future_local(async move {
                            let result = adw::gio::spawn_blocking(move || {
                                connector::create_profile(name, description)
                            })
                            .await;

                            match result {
                                Ok(Ok(ulid)) => {
                                    // Row 0 is "All Apps", profiles start at 1
                                    let (loaded, _) = profiles::load();
                                    let index = loaded
                                        .iter()
                                        .position(|p| p.ulid == ulid)
                                        .map(|i| i as i32 + 1)
                                        .unwrap_or(0);
                                    reload(index);
                                }
                                Ok(Err(e)) => eprintln!("create profile failed: {e}"),
                                Err(_) => eprintln!("create profile task panicked"),
                            }
                        });
                    },
                    || {},
                );
            }
        });
        app.add_action(&add_profile);

        // Edit app (click a card)
        content.connect_app_activated({
            let profiles = Rc::clone(&profiles);
            let reload = Rc::clone(&reload);
            let sidebar = sidebar.clone();
            let window = window.clone();
            move |app| {
                let index = sidebar.selected_index();
                let profile_name = profiles
                    .borrow()
                    .iter()
                    .find(|p| p.ulid == app.profile)
                    .map(|p| p.display_name())
                    .unwrap_or_else(|| app.profile.clone());
                let reload = Rc::clone(&reload);

                let reload = Rc::clone(&reload);
                ui::app_dialog::present(
                    &window,
                    ui::app_dialog::Target::Edit { app, profile_name: &profile_name },
                    move |_| reload(index),
                );
            }
        });

        let ffpwa = adw::gio::SimpleAction::new("firefoxpwa", None);
        ffpwa.connect_activate({
            let window = window.clone();
            let reload = Rc::clone(&reload);
            move |_, _| {
                let reload = Rc::clone(&reload);
                ui::firefoxpwa_settings::present(&window, move || reload(0));
            }
        });
        app.add_action(&ffpwa);

        let text_size = adw::gio::SimpleAction::new("text-size", None);
        text_size.connect_activate({
            let window = window.clone();
            move |_, _| ui::font_scale_dialog::present(&window)
        });
        app.add_action(&text_size);

        let about = adw::gio::SimpleAction::new("about", None);
        about.connect_activate({
            let window = window.clone();
            move |_, _| {
                let dialog = adw::AboutDialog::builder()
                    .application_name("FFPWA Manager")
                    .application_icon("io.github.ralphocdol.ffpwamanager")
                    .version(env!("CARGO_PKG_VERSION"))
                    .developer_name("Ralph Ocdol")
                    .copyright("© 2026 Ralph Ocdol")
                    .license("GPL-3.0-or-later")
                    .comments("Manage web apps installed with firefoxpwa")
                    .build();

                dialog.add_link(
                    "Source Code",
                    "https://github.com/ralphocdol/ffpwa-manager",
                );

                dialog.add_link(
                    "Support",
                    "https://ko-fi.com/ralphoc",
                );

                dialog.add_acknowledgement_section(
                    Some("Special Thanks"),
                    &[
                      "Filip Štamcar (PWAsForFirefox)",
                      "Mozilla (Firefox)",
                      "TheAssassin (linuxdeploy)",
                      "Simon Peter (appimagetool)",
                    ],
                );

                dialog.present(Some(&window));
            }
        });
        app.add_action(&about);

        // Keep initial focus on the first sidebar item instead of advancing to the second
        let focused_on_launch = Rc::new(Cell::new(false));
        window.connect_is_active_notify({
            let sidebar = sidebar.clone();
            let focused_on_launch = Rc::clone(&focused_on_launch);
            move |w| {
                if w.is_active() && !focused_on_launch.get() {
                    focused_on_launch.set(true);
                    if let Some(first) = sidebar.list.row_at_index(0) {
                        first.grab_focus();
                    }
                }
            }
        });

        window.present();
    });

    app.run()
}
