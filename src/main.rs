mod profiles;
mod ui;

use ui::{content::Content, sidebar::Sidebar};

use adw::prelude::*;
use libadwaita as adw;

fn main() -> adw::glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("io.github.ralphocdol.FirefoxPwaManager")
        .build();

    app.connect_activate(|app| {
      let (profiles, apps) = profiles::load();

      let sidebar = Sidebar::new();
      let content = Content::new();

      let mut items = vec![(
          "All Apps".to_string(),
          "Apps from every profile".to_string(),
          apps.len(),
      )];
      items.extend(profiles.iter().map(|p| {
          (
              p.display_name(),
              p.description(),
              apps.iter().filter(|a| a.profile == p.ulid).count(),
          )
      }));
      sidebar.set_items(&items);

      sidebar.list.connect_row_selected({
          let content = content.clone();
          move |_, row| {
              let Some(row) = row else { return };
              let (title, description, shown): (String, String, Vec<&profiles::App>) =
                  match row.index() {
                      0 => (
                          "All Apps".to_string(),
                          "Apps from every profile".to_string(),
                          apps.iter().collect(),
                      ),
                      i => {
                          let profile = &profiles[(i - 1) as usize];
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
        window.present();
    });

    app.run()
}