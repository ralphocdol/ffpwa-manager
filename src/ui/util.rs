use adw::gtk;
use libadwaita as adw;

/// The first icon name the current icon theme actually has.
/// Themes ship different names, and a missing one can leave a button empty.
pub fn first_icon(candidates: &[&'static str]) -> &'static str {
    let theme = gtk::gdk::Display::default().map(|d| gtk::IconTheme::for_display(&d));
    candidates
        .iter()
        .copied()
        .find(|name| theme.as_ref().is_some_and(|t| t.has_icon(name)))
        .unwrap_or(candidates[0])
}
