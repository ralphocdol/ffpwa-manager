use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;
use adw::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::connector::{self, SiteInstall};
use crate::detect::{self, Detected};

use super::icon::Preview;
use super::{custom_or_none, entry, opt, Form};

pub(super) struct AddForm {
    pub(super) url_row: adw::EntryRow,
    detect_btn: gtk::Button,
    manifest_row: adw::EntryRow,
    profile_row: adw::ComboRow,
    new_profile_row: adw::EntryRow,
    profiles: Vec<(String, String)>,
    new_index: u32,
}

impl AddForm {
    pub(super) fn new(profiles: Vec<(String, String)>) -> Self {
        let url_row = entry("Website address", "");
        let detect_btn = gtk::Button::builder()
            .icon_name("system-search-symbolic")
            .tooltip_text("Detect manifest")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .build();
        url_row.add_suffix(&detect_btn);

        let manifest_row = entry("Manifest URL", "");
        manifest_row.set_tooltip_text(Some(
            "Leave empty to install the website address without a manifest",
        ));

        // "+ New Profile" first, then the existing profiles
        let mut labels: Vec<&str> = vec!["+ New Profile"];
        labels.extend(profiles.iter().map(|(_, n)| n.as_str()));
        let new_index = 0u32;
        let profile_row = adw::ComboRow::builder()
            .title("Profile")
            .model(&gtk::StringList::new(&labels))
            .build();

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

    pub(super) fn site_group(&self) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::new();
        group.add(&self.url_row);
        group.add(&self.manifest_row);
        group
    }

    pub(super) fn profile_group(&self) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::new();
        group.add(&self.profile_row);
        group.add(&self.new_profile_row);
        group
    }
}

pub(super) fn wire_add(
    dialog: &adw::Dialog,
    header: &adw::HeaderBar,
    banner: &adw::Banner,
    form: &Rc<Form>,
    preview: &Rc<Preview>,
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

    // Install needs a name and either a manifest URL or a website address
    let update_install: Rc<dyn Fn()> = Rc::new({
        let install = install.clone();
        let url_row = url_row.clone();
        let manifest_row = manifest_row.clone();
        let form = Rc::clone(form);
        move || {
            let named = !form.name_row.text().trim().is_empty();
            let address = url_row.text();
            let address_ok =
                address.trim().is_empty() || detect::is_valid_address(&address);
            let located = !manifest_row.text().trim().is_empty()
                || !address.trim().is_empty();
            install.set_sensitive(named && address_ok && located);
        }
    });
    manifest_row.connect_changed({
        let update_install = Rc::clone(&update_install);
        move |_| update_install()
    });
    url_row.connect_changed({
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
        let preview = Rc::clone(preview);
        let detected = Rc::clone(&detected);
        move || {
            let input = url_row.text().to_string();
            banner.set_revealed(false);
            detect_btn.set_sensitive(false);

            let manifest_row = manifest_row.clone();
            let detect_btn = detect_btn.clone();
            let banner = banner.clone();
            let form = Rc::clone(&form);
            let preview = Rc::clone(&preview);
            let detected = Rc::clone(&detected);
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || detect::detect(&input)).await;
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
                        preview.set_default_from_bytes(found.icon.as_deref());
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
        let url_row = url_row.clone();
        let manifest_row = manifest_row.clone();
        let profile_row = profile_row.clone();
        let new_profile_row = new_profile_row.clone();
        let detected = Rc::clone(&detected);
        let created = Rc::clone(&created);
        move |_| {
            let mut manifest_url = manifest_row.text().trim().to_string();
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

            // No manifest: install the website address directly.
            let document_url = if manifest_url.is_empty() {
                match detect::manifestless_install(
                    &url_row.text(),
                    opt(&form.start_row.text()).as_deref(),
                ) {
                    Ok((manifest, document)) => {
                        manifest_url = manifest;
                        Some(document)
                    }
                    Err(e) => {
                        banner.set_title(&e);
                        banner.set_revealed(true);
                        return;
                    }
                }
            } else {
                found.as_ref().map(|f| f.document_url.clone())
            };

            let params = SiteInstall {
                manifest_url,
                document_url,
                name,
                description,
                start_url: opt(&form.start_row.text()),
                icon_url: opt(&form.icon_url()),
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
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(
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
