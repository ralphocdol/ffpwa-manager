mod connector;
mod profiles;
mod ui;
mod settings;

use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;
use ui::{content::Content, sidebar::Sidebar};

/// linuxdeploy's GTK plugin forces GTK_THEME=Adwaita:*, which makes libadwaita
/// fall back to plain GTK styling. Undo that before GTK starts.
fn undo_appimage_theme_override() {
    if std::env::var_os("APPDIR").is_none() {
        return;
    }
    let forced = std::env::var("GTK_THEME")
        .map(|t| t.starts_with("Adwaita:"))
        .unwrap_or(false);
    if forced {
        // SAFETY: called first thing in main, before any threads are started.
        unsafe { std::env::remove_var("GTK_THEME") };
    }
}

fn main() -> adw::glib::ExitCode {
    undo_appimage_theme_override();
    let app = adw::Application::builder()
        .application_id("io.github.ralphocdol.ffpwamanager")
        .build();

    app.connect_activate(|app| {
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
                if let Some(row) = sidebar.list.row_at_index(index) {
                    sidebar.list.select_row(Some(&row));
                }
            }
        });

        let selected: Rc<RefCell<Option<profiles::Profile>>> = Rc::new(RefCell::new(None));
        sidebar.list.connect_row_selected({
            let content = content.clone();
            let selected = Rc::clone(&selected);
            let profiles = Rc::clone(&profiles);
            let apps = Rc::clone(&apps);
            move |_, row| {
                let Some(row) = row else { return };
                let apps = apps.borrow();
                let profiles = profiles.borrow();
                let (title, description, shown): (String, String, Vec<&profiles::App>) =
                    match row.index() {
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

        if let Some(first) = sidebar.list.row_at_index(0) {
            sidebar.list.select_row(Some(&first));
        }

        let split = adw::NavigationSplitView::new();
        split.set_sidebar(Some(&sidebar.page));
        split.set_content(Some(&content.page));

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("FFPWA Manager")
            .width_request(600)
            .default_width(1200)
            .default_height(710)
            .content(&split)
            .build();

        // Edit profile
        content.edit_button.connect_clicked({
            let selected = Rc::clone(&selected);
            let reload = Rc::clone(&reload);
            let sidebar = sidebar.clone();
            let window = window.clone();
            move |_| {
                let Some(profile) = selected.borrow().clone() else { return };
                let index = sidebar.list.selected_row().map(|r| r.index()).unwrap_or(0);
                let id = profile.ulid.clone();
                let reload = Rc::clone(&reload);

                ui::profile_dialog::present(&window, &profile, move |name, description| {
                    let id = id.clone();
                    let reload = Rc::clone(&reload);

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
                });
            }
        });

        // Edit app (click a card)
        content.connect_app_activated({
            let profiles = Rc::clone(&profiles);
            let reload = Rc::clone(&reload);
            let sidebar = sidebar.clone();
            let window = window.clone();
            move |app| {
                let index = sidebar.list.selected_row().map(|r| r.index()).unwrap_or(0);
                let profile_name = profiles
                    .borrow()
                    .iter()
                    .find(|p| p.ulid == app.profile)
                    .map(|p| p.display_name())
                    .unwrap_or_else(|| app.profile.clone());
                let reload = Rc::clone(&reload);

                let reload = Rc::clone(&reload);
                ui::app_dialog::present(&window, app, &profile_name, move || reload(index));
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
                    ],
                );

                dialog.present(Some(&window));
            }
        });
        app.add_action(&about);

        window.present();
    });

    app.run()
}