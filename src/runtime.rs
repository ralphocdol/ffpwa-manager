// src/runtime.rs
use std::path::Path;

#[rustfmt::skip]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Runtime { Flatpak, AppImage, Native }

#[rustfmt::skip]
pub fn runtime() -> Runtime {
    if Path::new("/.flatpak-info").exists() { Runtime::Flatpak }
    else if std::env::var_os("APPIMAGE").is_some() { Runtime::AppImage }
    else { Runtime::Native }
}
