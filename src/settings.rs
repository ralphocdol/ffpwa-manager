use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use crate::runtime::{runtime, Runtime};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// firefoxpwa's user data directory. None = firefoxpwa's own default.
    pub data_dir: Option<PathBuf>,
    /// firefoxpwa's system data directory. None = firefoxpwa's own default.
    pub sys_dir: Option<PathBuf>,
    /// firefoxpwa-connector executable. None = default location.
    pub connector: Option<PathBuf>,
    /// Text size of this app in percent. None = 100% (follow the system as is).
    pub text_scale: Option<u32>,
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

pub fn flatpak_app_dir() -> PathBuf {
    let id = std::env::var("FLATPAK_ID")
        .unwrap_or_else(|_| "io.github.ralphocdol.ffpwamanager".to_string());
    home().join(".var/app").join(id)
}

pub fn native_root() -> PathBuf {
    flatpak_app_dir().join("firefoxpwa")
}

fn xdg_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

pub fn settings_dir() -> PathBuf {
    xdg_dir("XDG_CONFIG_HOME", ".config").join("ffpwa-manager")
}

fn settings_file() -> PathBuf {
    settings_dir().join("settings.json")
}

impl Settings {
    /// Mirrors firefoxpwa: FFPWA_USERDATA wins, then XDG_DATA_HOME, then ~/.local/share.
    pub fn default_data_dir() -> PathBuf {
        if let Some(value) = std::env::var_os("FFPWA_USERDATA") {
            let text = value.to_string_lossy();
            return match text.strip_prefix('~') {
                Some(rest) => home().join(rest.trim_start_matches('/')),
                None => PathBuf::from(text.to_string()),
            };
        }
        xdg_dir("XDG_DATA_HOME", ".local/share").join("firefoxpwa/")
    }

    pub fn default_connector() -> PathBuf {
        match runtime() {
            Runtime::Flatpak => native_root().join("bin/firefoxpwa-connector"),
            _ => PathBuf::from("/usr/libexec/firefoxpwa-connector"),
        }
    }

    /// Mirrors firefoxpwa: FFPWA_SYSDATA wins, then the packaged default.
    pub fn default_sys_dir() -> PathBuf {
        if let Some(value) = std::env::var_os("FFPWA_SYSDATA") {
            let text = value.to_string_lossy();
            return match text.strip_prefix('~') {
                Some(rest) => home().join(rest.trim_start_matches('/')),
                None => PathBuf::from(text.to_string()),
            };
        }
        match runtime() {
            Runtime::Flatpak => native_root().join("share/firefoxpwa"),
            _ => PathBuf::from("/usr/share/firefoxpwa/"),
        }
    }

    pub fn data_dir(&self) -> PathBuf {
        self.data_dir.clone().unwrap_or_else(Self::default_data_dir)
    }

    /// Some only when overridden, so the connector keeps its own defaults otherwise.
    pub fn data_dir_override(&self) -> Option<&Path> {
        self.data_dir.as_deref()
    }

    pub fn sys_dir(&self) -> PathBuf {
        self.sys_dir.clone().unwrap_or_else(Self::default_sys_dir)
    }

    /// Some only when overridden, so the connector keeps its own defaults otherwise.
    pub fn sys_dir_override(&self) -> Option<&Path> {
        self.sys_dir.as_deref()
    }

    pub fn config_file(&self) -> PathBuf {
        self.data_dir().join("config.json")
    }

    pub fn connector_path(&self) -> PathBuf {
        self.connector.clone().unwrap_or_else(Self::default_connector)
    }

    pub fn text_scale_percent(&self) -> u32 {
        self.text_scale.unwrap_or(100).clamp(50, 200)
    }

    pub fn has_dir_env_mismatch(&self) -> bool {
        self.data_dir() != Self::default_data_dir() || self.sys_dir() != Self::default_sys_dir()
    }

    fn load() -> Self {
        std::fs::read_to_string(settings_file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(settings_dir())?;
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(settings_file(), text)
    }
}

static CURRENT: OnceLock<RwLock<Settings>> = OnceLock::new();

fn cell() -> &'static RwLock<Settings> {
    CURRENT.get_or_init(|| RwLock::new(Settings::load()))
}

pub fn get() -> Settings {
    cell().read().unwrap().clone()
}

pub fn set(new: Settings) {
    if let Err(e) = new.save() {
        eprintln!("cannot save settings: {e}");
    }
    *cell().write().unwrap() = new;
}