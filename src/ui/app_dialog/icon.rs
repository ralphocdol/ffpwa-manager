use adw::gtk;
use adw::prelude::*;
use adw::{gio, glib};
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use crate::detect;
use crate::profiles::App;
use crate::ui::util::first_icon;

use super::Form;

enum DefaultIcon {
    Theme(String),
    Texture(gtk::gdk::Texture),
}

const THEME_SIZES: [i32; 13] = [16, 22, 24, 32, 36, 48, 64, 72, 96, 128, 192, 256, 512];

fn is_listed_size(width: i32, height: i32) -> bool {
    width == height && THEME_SIZES.contains(&width)
}

pub(super) struct Preview {
    pub(super) root: gtk::Box,
    icon: gtk::Image,
    default_icon: RefCell<DefaultIcon>,
    showing_override: Cell<bool>,
    generation: Cell<u32>,
    banner: adw::Banner,
    hint: RefCell<Option<String>>,
    embed_btn: gtk::Button,
}

impl Preview {
    pub(super) fn new(
        app: Option<&App>,
        form: &Rc<Form>,
        address: Option<&adw::EntryRow>,
        banner: &adw::Banner,
    ) -> Rc<Self> {
        let default_icon = match app {
            // Installed apps have their icon registered in the icon theme under this name
            Some(app) => DefaultIcon::Theme(format!("FFPWA-{}", app.ulid)),
            None => DefaultIcon::Theme("web-browser-symbolic".to_string()),
        };

        let icon = gtk::Image::builder()
            .pixel_size(64)
            .valign(gtk::Align::Center)
            .margin_start(14)
            .build();

        let name = gtk::Label::builder()
            .halign(gtk::Align::Start)
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(20)
            .css_classes(["heading"])
            .build();

        let subtitle = gtk::Label::builder()
            .halign(gtk::Align::Start)
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(24)
            .css_classes(["dim-label", "caption"])
            .build();

        let text = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .valign(gtk::Align::Center)
            .hexpand(true)
            .margin_start(8)
            .margin_end(14)
            .build();
        text.append(&name);
        text.append(&subtitle);

        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .height_request(92)
            .css_classes(["card"])
            .build();
        root.append(&icon);
        root.append(&text);

        let show_name = {
            let name = name.clone();
            move |text: &str| {
                let text = text.trim();
                name.set_text(if text.is_empty() { "New web app" } else { text });
            }
        };
        show_name(&form.name_row.text());
        form.name_row
            .connect_changed(move |row| show_name(&row.text()));

        match (app, address) {
            (Some(app), _) => subtitle.set_text(&app.url()),
            (None, Some(url_row)) => {
                subtitle.set_text(&url_row.text());
                let subtitle = subtitle.clone();
                url_row.connect_changed(move |row| subtitle.set_text(&row.text()));
            }
            _ => {}
        }

        let preview = Rc::new(Self {
            root,
            icon,
            default_icon: RefCell::new(default_icon),
            showing_override: Cell::new(false),
            generation: Cell::new(0),
            banner: banner.clone(),
            hint: RefCell::new(None),
            embed_btn: form.icon_embed_btn.clone(),
        });
        preview.show_default();

        // Follow the Icon URL field once typing pauses
        let initial = form.icon_url();
        form.icon_row.connect_changed({
            let preview = Rc::clone(&preview);
            let form = Rc::clone(form);
            move |_| preview.icon_url_changed(form.icon_url(), initial.clone())
        });

        preview
    }

    fn show_default(&self) {
        self.showing_override.set(false);
        match &*self.default_icon.borrow() {
            DefaultIcon::Theme(name) => {
                let icon_name = first_icon(&[
                    name.as_str(),
                    "applications-internet-symbolic",
                    "web-browser-symbolic",
                ]);
                self.icon.set_icon_name(Some(icon_name));
            }
            DefaultIcon::Texture(texture) => self.icon.set_paintable(Some(texture)),
        }
    }

    fn show_broken(&self) {
        self.showing_override.set(true);
        self.icon.set_icon_name(Some(first_icon(&[
            "image-missing-symbolic",
            "dialog-question-symbolic",
            "applications-internet-symbolic",
        ])));
    }

    pub(super) fn set_default_from_bytes(&self, bytes: Option<&[u8]>) {
        let texture = bytes.and_then(|b| gtk::gdk::Texture::from_bytes(&glib::Bytes::from(b)).ok());
        *self.default_icon.borrow_mut() = match texture {
            Some(texture) => DefaultIcon::Texture(texture),
            None => DefaultIcon::Theme("applications-internet-symbolic".to_string()),
        };
        if !self.showing_override.get() {
            self.show_default();
        }
    }

    /// Shows (or removes) the size hint in the dialog's banner
    fn set_size_hint(&self, size: Option<(i32, i32)>) {
        self.embed_btn.set_visible(size.is_some());
        match size {
            Some((w, h)) => {
                let text = format!(
                    "This image is {w}×{h}. Launchers may not find icon sizes like this. \
                     The download button on the Icon URL row embeds it as a {ICON_SIZE}×{ICON_SIZE} PNG."
                );
                self.banner.set_title(&text);
                self.banner.set_button_label(None);
                self.banner.set_revealed(true);
                *self.hint.borrow_mut() = Some(text);
            }
            None => {
                if let Some(text) = self.hint.borrow_mut().take() {
                    if self.banner.title().as_str() == text {
                        self.banner.set_revealed(false);
                    }
                }
            }
        }
    }

    fn icon_url_changed(self: &Rc<Self>, url: String, initial: String) {
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        self.set_size_hint(None);

        if url.is_empty() || url == initial {
            self.show_default();
            return;
        }

        if url.starts_with("data:") {
            let texture = decode_data_url(&url).and_then(|bytes| {
                gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)).ok()
            });
            match texture {
                Some(texture) => {
                    self.showing_override.set(true);
                    self.icon.set_paintable(Some(&texture));
                }
                None => self.show_broken(),
            }
            return;
        }

        let preview = Rc::clone(self);
        glib::timeout_add_local_once(Duration::from_millis(700), move || {
            if preview.generation.get() != generation {
                return;
            }
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || detect::fetch_image(&url)).await;
                if preview.generation.get() != generation {
                    return;
                }
                match result {
                    Ok(Ok(bytes)) => {
                        // SVGs scale on their own, so their size doesn't matter
                        let is_svg = sniff_image_type(&bytes) == Some("image/svg+xml");
                        match gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)) {
                            Ok(texture) => {
                                preview.showing_override.set(true);
                                preview.icon.set_paintable(Some(&texture));
                                let (w, h) = (texture.width(), texture.height());
                                if !is_svg && !is_listed_size(w, h) {
                                    preview.set_size_hint(Some((w, h)));
                                }
                            }
                            Err(_) => preview.show_broken(),
                        }
                    }
                    _ => preview.show_broken(),
                }
            });
        });
    }
}

/// Decode the bytes inside a data: URL (base64 or percent-encoded)
fn decode_data_url(url: &str) -> Option<Vec<u8>> {
    let rest = url.strip_prefix("data:")?;
    let (header, payload) = rest.split_once(',')?;
    if header.ends_with(";base64") {
        Some(glib::base64_decode(payload))
    } else {
        glib::Uri::unescape_string(payload, None).map(|s| s.as_bytes().to_vec())
    }
}

/// The image type, judged from the first bytes (the file name can lie)
fn sniff_image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(&[0, 0, 1, 0]) {
        Some("image/x-icon")
    } else {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_lowercase();
        head.contains("<svg").then_some("image/svg+xml")
    }
}

/// Edge length of the square PNG that local images are converted to. FirefoxPWA names
/// the icon folder after the image's exact size, and hicolor only has certain sizes;
/// 256 matches its 256x256 folder, which serves requests from 64 to 256 px.
/// (Use 512 for a sharper icon at larger sizes, at a bigger file.)
pub(super) const ICON_SIZE: i32 = 256;

/// Scale an image to fit ICON_SIZE x ICON_SIZE, centered on a transparent square,
/// and return it as PNG bytes. Returns None if GTK can't read the image.
fn to_square_png(bytes: &[u8]) -> Option<Vec<u8>> {
    use gtk::gdk_pixbuf::{Colorspace, Pixbuf};

    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from(bytes));
    let scaled =
        Pixbuf::from_stream_at_scale(&stream, ICON_SIZE, ICON_SIZE, true, gio::Cancellable::NONE)
            .ok()?;

    // Always a full square, so a wide or tall image can't end up in a folder like 256x200
    let canvas = Pixbuf::new(Colorspace::Rgb, true, 8, ICON_SIZE, ICON_SIZE)?;
    canvas.fill(0x0000_0000);

    let (w, h) = (scaled.width(), scaled.height());
    #[rustfmt::skip]
    scaled.copy_area(0, 0, w, h, &canvas, (ICON_SIZE - w) / 2, (ICON_SIZE - h) / 2);

    Some(
        gtk::gdk::Texture::for_pixbuf(&canvas)
            .save_to_png_bytes()
            .to_vec(),
    )
}

/// FirefoxPWA only takes icons by URL, and a data: URL is how a local file gets there.
/// Raster images are first converted to a square PNG (see `to_square_png`).
fn icon_data_url(bytes: &[u8]) -> Result<String, &'static str> {
    const MAX_INPUT: usize = 10_000_000; // only so a huge file can't stall the app
    const MAX_SVG: usize = 500_000; // SVGs are stored as they are, so they need a cap

    if bytes.len() > MAX_INPUT {
        return Err("That file is too large (10 MB at most)");
    }
    let mime = sniff_image_type(bytes)
        .ok_or("That doesn't look like a PNG, JPEG, GIF, WebP, ICO or SVG image")?;

    // SVGs scale on their own; everything else becomes a square PNG
    let (mime, data) = if mime == "image/svg+xml" {
        if bytes.len() > MAX_SVG {
            return Err("That SVG is too large (500 KB at most)");
        }
        (mime, bytes.to_vec())
    } else {
        let png = to_square_png(bytes)
            .ok_or("This system can't read that image format (try PNG or JPEG)")?;
        ("image/png", png)
    };

    Ok(format!("data:{mime};base64,{}", glib::base64_encode(&data)))
}

/// The clear button, plus a guard for pasted data: URIs (a long line freezes the text field)
pub(super) fn wire_icon_field(form: &Rc<Form>) {
    form.icon_clear_btn.connect_clicked({
        let form = Rc::clone(form);
        move |_| form.clear_icon()
    });

    form.icon_row.connect_changed({
        let form = Rc::clone(form);
        move |row| {
            if form.icon_data.borrow().is_some() {
                return; // already a local image
            }
            let text = row.text();
            if text.starts_with("data:") && text.len() > 256 {
                let uri = decode_data_url(&text)
                    .and_then(|bytes| icon_data_url(&bytes).ok())
                    .unwrap_or_else(|| text.trim().to_string());
                form.set_icon_data(uri);
            }
        }
    });
}

pub(super) fn wire_icon_file_button(form: &Rc<Form>, banner: &adw::Banner) {
    form.icon_file_btn.connect_clicked({
        let form = Rc::clone(form);
        let banner = banner.clone();
        move |btn| {
            let images = gtk::FileFilter::new();
            images.set_name(Some("Images"));
            for mime in [
                "image/png",
                "image/jpeg",
                "image/gif",
                "image/webp",
                "image/svg+xml",
                "image/x-icon",
                "image/vnd.microsoft.icon",
            ] {
                images.add_mime_type(mime);
            }
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&images);

            let chooser = gtk::FileDialog::builder()
                .title("Choose an icon")
                .filters(&filters)
                .build();

            let window = btn.root().and_downcast::<gtk::Window>();
            let form = Rc::clone(&form);
            let banner = banner.clone();
            glib::spawn_future_local(async move {
                let fail = |message: &str| {
                    banner.set_title(message);
                    banner.set_button_label(None);
                    banner.set_revealed(true);
                };

                let file = match chooser.open_future(window.as_ref()).await {
                    Ok(file) => file,
                    Err(e) => {
                        // Closing the chooser isn't an error worth showing
                        if !e.matches(gtk::DialogError::Dismissed)
                            && !e.matches(gtk::DialogError::Cancelled)
                        {
                            fail(&format!("Could not open the file chooser: {e}"));
                        }
                        return;
                    }
                };

                match file.load_contents_future().await {
                    Ok((bytes, _)) => match icon_data_url(&bytes) {
                        Ok(url) => {
                            banner.set_revealed(false);
                            form.set_icon_data(url);
                        }
                        Err(message) => fail(message),
                    },
                    Err(e) => fail(&format!("Could not read the file: {e}")),
                }
            });
        }
    });
}

/// Download the image behind an Icon URL and embed it as a square PNG
pub(super) fn wire_icon_embed_button(form: &Rc<Form>, banner: &adw::Banner) {
    form.icon_embed_btn.connect_clicked({
        let form = Rc::clone(form);
        let banner = banner.clone();
        move |btn| {
            let url = form.icon_url();
            let requested = url.clone();
            banner.set_revealed(false);
            btn.set_sensitive(false);

            let btn = btn.clone();
            let form = Rc::clone(&form);
            let banner = banner.clone();
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || detect::fetch_image(&url)).await;
                btn.set_sensitive(true);

                // The field was edited while downloading: this image is stale
                if form.icon_url() != requested {
                    return;
                }

                let fail = |message: &str| {
                    banner.set_title(message);
                    banner.set_button_label(None);
                    banner.set_revealed(true);
                };
                match result {
                    Ok(Ok(bytes)) => match icon_data_url(&bytes) {
                        Ok(uri) => form.set_icon_data(uri),
                        Err(message) => fail(message),
                    },
                    Ok(Err(e)) => fail(&format!("Could not download the image: {e}")),
                    Err(_) => fail("The download failed unexpectedly"),
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_square_sizes_are_accepted() {
        assert!(is_listed_size(256, 256));
        assert!(is_listed_size(512, 512));
        assert!(!is_listed_size(256, 128));
        assert!(!is_listed_size(100, 100));
    }

    #[test]
    fn image_type_is_sniffed_from_the_bytes() {
        assert_eq!(
            sniff_image_type(&[0x89, b'P', b'N', b'G', 0x0D]),
            Some("image/png")
        );
        assert_eq!(
            sniff_image_type(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(sniff_image_type(b"GIF89a"), Some("image/gif"));
        assert_eq!(sniff_image_type(b"RIFF1234WEBP0"), Some("image/webp"));
        assert_eq!(sniff_image_type(&[0, 0, 1, 0, 0]), Some("image/x-icon"));
        assert_eq!(
            sniff_image_type(b"<svg xmlns=\"http://www.w3.org/2000/svg\">"),
            Some("image/svg+xml")
        );
        assert_eq!(sniff_image_type(b"not an image"), None);
    }

    #[test]
    fn data_urls_decode_base64_and_percent_encoding() {
        assert_eq!(
            decode_data_url("data:image/png;base64,aGVsbG8="),
            Some(b"hello".to_vec())
        );
        assert_eq!(
            decode_data_url("data:text/plain,hello%20world").as_deref(),
            Some(&b"hello world"[..])
        );
        assert_eq!(decode_data_url("not a data url"), None);
    }

    #[test]
    fn icon_data_url_rejects_unknown_formats() {
        assert_eq!(
            icon_data_url(b"not an image"),
            Err("That doesn't look like a PNG, JPEG, GIF, WebP, ICO or SVG image")
        );
    }

    #[test]
    fn icon_data_url_keeps_svgs_as_is() {
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
        let url = icon_data_url(svg).unwrap();
        assert!(url.starts_with("data:image/svg+xml;base64,"));
        assert_eq!(decode_data_url(&url).as_deref(), Some(&svg[..]));
    }
}
