use libadwaita::gtk;

pub fn load_css() {
    let provider = gtk::CssProvider::new();

    provider.load_from_data(
        "
          .count-badge {
            min-width: 1.5em;
            padding: 3px 6px;
            border-radius: 6px;
            background-color: alpha(currentColor, 0.08);
            font-size: 0.8em;
            font-weight: 700;
          }

          .launch-button {
              min-width: 20px;
              min-height: 20px;
          }

          .launch-button image {
              -gtk-icon-size: 12px;
          }
        "
    );

    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}