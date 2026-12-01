mod connector;
mod profiles;
mod ui;

use adw::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;
use ui::{content::Content, sidebar::Sidebar};

fn main() -> adw::glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("io.github.ralphocdol.FirefoxPwaManager")
        .build();

    app.connect_activate(|app| {
        let (profiles, apps) = profiles::load();
        let profiles = Rc::new(RefCell::new(profiles));
        let apps = Rc::new(apps);

        let sidebar = Sidebar::new();
        let content = Content::new();

        let items_for = Rc::new({
            let profiles = Rc::clone(&profiles);
            let apps = Rc::clone(&apps);
            move || {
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

        let selected: Rc<RefCell<Option<profiles::Profile>>> = Rc::new(RefCell::new(None));
        sidebar.list.connect_row_selected({
            let content = content.clone();
            let selected = Rc::clone(&selected);
            let profiles = Rc::clone(&profiles);
            let apps = Rc::clone(&apps);
            move |_, row| {
                let Some(row) = row else { return };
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
                            let profiles = profiles.borrow();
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
            .title("Firefox PWA Manager")
            .default_width(1200)
            .default_height(800)
            .content(&split)
            .build();

        content.edit_button.connect_clicked({
            let selected = Rc::clone(&selected);
            let profiles = Rc::clone(&profiles);
            let items_for = Rc::clone(&items_for);
            let sidebar = sidebar.clone();
            let window = window.clone();
            move |_| {
                let Some(profile) = selected.borrow().clone() else { return };
                let index = sidebar.list.selected_row().map(|r| r.index()).unwrap_or(0);
                let id = profile.ulid.clone();
                let profiles = Rc::clone(&profiles);
                let items_for = Rc::clone(&items_for);
                let sidebar = sidebar.clone();

                ui::profile_dialog::present(&window, &profile, move |name, description| {
                    let id = id.clone();
                    let profiles = Rc::clone(&profiles);
                    let items_for = Rc::clone(&items_for);
                    let sidebar = sidebar.clone();

                    adw::glib::spawn_future_local(async move {
                        let result = adw::gio::spawn_blocking(move || {
                            connector::update_profile(&id, name, description)
                        })
                        .await;

                        match result {
                            Ok(Ok(())) => {
                                let (p, _) = profiles::load();
                                *profiles.borrow_mut() = p;
                                sidebar.set_items(&items_for());
                                if let Some(row) = sidebar.list.row_at_index(index) {
                                    sidebar.list.select_row(Some(&row));
                                }
                            }
                            Ok(Err(e)) => eprintln!("save failed: {e}"),
                            Err(_) => eprintln!("save task panicked"),
                        }
                    });
                });
            }
        });

        window.present();
    });

    app.run()
}