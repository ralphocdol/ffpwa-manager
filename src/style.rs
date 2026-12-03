use libadwaita::gtk;

pub fn load_css() {
    let provider = gtk::CssProvider::new();

    provider.load_from_data(
        "
          .count-badge {
            min-width: 1.5em;
            padding: 3px 6px;
            text-align: center;
            border-radius: 6px;
            background-color: alpha(currentColor, 0.08);
          }
        "
    );

    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}