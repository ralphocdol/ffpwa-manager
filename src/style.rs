use libadwaita::gtk;
use std::cell::Cell;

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

          banner.warning {
            --banner-color: var(--warning-bg-color);
          }

          banner.experimental-banner > revealer > widget {
            padding: 0px 6px;
          }

          .launcher-prefix-view,
          .launcher-prefix-view > text,
          .launcher-prefix-view > border {
            background: transparent;
          }

          .launcher-prefix-view > text {
            font-family: var(--monospace-font-family, monospace);
            font-size: var(--monospace-font-size, inherit);
          }
        ",
    );

    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

thread_local! {
    /// System font DPI value before text scaling was applied.
    static BASE_DPI: Cell<Option<i32>> = const { Cell::new(None) };
}

/// Scales all text in the app. 100 means "exactly what the system says".
pub fn apply_text_scale(percent: u32) {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };

    BASE_DPI.with(|base| {
        // No changes needed at 100% before scaling has been applied.
        if percent == 100 && base.get().is_none() {
            return;
        }

        let base_dpi = base.get().unwrap_or_else(|| {
            let current = settings.gtk_xft_dpi();
            let current = if current > 0 { current } else { 96 * 1024 }; // -1 = GTK default
            base.set(Some(current));
            current
        });

        settings.set_gtk_xft_dpi((base_dpi as f64 * percent as f64 / 100.0).round() as i32);
    });
}
