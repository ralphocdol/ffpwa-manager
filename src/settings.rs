use crate::runtime::{Runtime, runtime};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BinarySource {
    #[default]
    System,
    Managed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Which firefoxpwa binaries to use. System uses the host installation; Managed uses
    /// binaries extracted by this app into an app-owned directory.
    pub binary_source: BinarySource,
    /// firefoxpwa's user data directory. None = firefoxpwa's own default.
    pub data_dir: Option<PathBuf>,
    /// firefoxpwa's system data directory. None = firefoxpwa's own default.
    pub sys_dir: Option<PathBuf>,
    /// firefoxpwa-connector executable. None = default location.
    pub connector: Option<PathBuf>,
    /// Desktop Exec prefix used to launch web apps. None = the runtime default
    /// (run-firefoxpwa for Managed, untouched launchers for System).
    pub launch_command: Option<String>,
    /// How the sandbox app ID is determined.
    /// "none" = no override, "appmanager" and "custom" = use sandbox_app_id as-is.
    pub sandbox_preset: Option<String>,
    /// Value for the selected sandbox preset (custom app ID, or the full app ID for "appmanager").
    pub sandbox_app_id: Option<String>,
    /// Executable for the AppManager sandbox launcher command.
    pub sandbox_exec: Option<String>,
    /// Sandbox run ID for the AppManager sandbox launcher command.
    pub sandbox_run_id: Option<String>,
    /// Target path for the AppManager sandbox launcher command.
    pub sandbox_target: Option<String>,
    /// Text size of this app in percent. None = 100% (follow the system as is).
    pub text_scale: Option<u32>,
    /// Unix timestamp of the last FirefoxPWA native update check.
    pub native_checked_at: Option<u64>,
    /// Latest FirefoxPWA version reported by the last native update check.
    pub native_latest_version: Option<String>,
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

pub fn flatpak_app_dir() -> PathBuf {
    let id = std::env::var("FLATPAK_ID")
        .unwrap_or_else(|_| "io.github.ralphocdol.ffpwamanager".to_string());
    home().join(".var/app").join(id)
}

fn xdg_data_home() -> PathBuf {
    xdg_dir("XDG_DATA_HOME", ".local/share")
}

/// App-owned location for managed firefoxpwa binaries/data (native builds).
pub fn native_managed_root() -> PathBuf {
    xdg_data_home().join("ffpwa-manager").join("firefoxpwa")
}

/// Root containing managed firefoxpwa binaries/data for the current runtime.
pub fn managed_root() -> PathBuf {
    match runtime() {
        Runtime::Flatpak => flatpak_app_dir().join("firefoxpwa"),
        _ => native_managed_root(),
    }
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
    /// In native Managed mode, defaults to an app-owned userdata directory to avoid conflicts
    /// with a system firefoxpwa installation.
    pub fn default_data_dir() -> PathBuf {
        if crate::runtime::runtime() != Runtime::Flatpak
            && get().binary_source == BinarySource::Managed
        {
            return native_managed_root().join("userdata");
        }
        if let Some(value) = std::env::var_os("FFPWA_USERDATA") {
            let text = value.to_string_lossy();
            return match text.strip_prefix('~') {
                Some(rest) => home().join(rest.trim_start_matches('/')),
                None => PathBuf::from(text.to_string()),
            };
        }
        xdg_data_home().join("firefoxpwa/")
    }

    pub fn uses_managed(&self) -> bool {
        runtime() == Runtime::Flatpak || self.binary_source == BinarySource::Managed
    }

    pub fn managed_launcher(&self) -> PathBuf {
        managed_root().join("bin").join("run-firefoxpwa")
    }

    pub fn managed_firefoxpwa(&self) -> PathBuf {
        managed_root().join("bin").join("firefoxpwa")
    }

    pub fn managed_launcher_env_file(&self) -> PathBuf {
        managed_root().join("launcher-env")
    }

    /// Custom web app launcher command, without surrounding whitespace.
    pub fn launch_command(&self) -> Option<&str> {
        self.launch_command
            .as_deref()
            .map(str::trim)
            .filter(|command| !command.is_empty())
    }

    pub fn sandbox_preset(&self) -> &str {
        self.sandbox_preset.as_deref().unwrap_or("none")
    }

    /// The configured sandbox ID value, without surrounding whitespace.
    pub fn sandbox_app_id(&self) -> Option<&str> {
        self.sandbox_app_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    /// The configured sandbox Executable, without surrounding whitespace.
    pub fn sandbox_exec(&self) -> Option<&str> {
        self.sandbox_exec
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    /// The configured sandbox run ID, without surrounding whitespace.
    pub fn sandbox_run_id(&self) -> Option<&str> {
        self.sandbox_run_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    /// The configured sandbox Target, without surrounding whitespace.
    pub fn sandbox_target(&self) -> Option<&str> {
        self.sandbox_target
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    /// Whether installed web app launchers need to be rewritten.
    pub fn rewrites_launchers(&self) -> bool {
        self.uses_managed() || self.launch_command().is_some()
    }

    pub fn default_connector() -> PathBuf {
        Self::default_connector_for(get().binary_source)
    }

    pub fn default_connector_for(source: BinarySource) -> PathBuf {
        match runtime() {
            Runtime::Flatpak => managed_root().join("bin/firefoxpwa-connector"),
            _ => match source {
                BinarySource::Managed => native_managed_root().join("bin/firefoxpwa-connector"),
                BinarySource::System => PathBuf::from("/usr/libexec/firefoxpwa-connector"),
            },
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
        Self::default_sys_dir_for(get().binary_source)
    }

    pub fn default_sys_dir_for(source: BinarySource) -> PathBuf {
        match runtime() {
            Runtime::Flatpak => managed_root().join("share/firefoxpwa"),
            _ => match source {
                BinarySource::Managed => native_managed_root().join("share/firefoxpwa"),
                BinarySource::System => PathBuf::from("/usr/share/firefoxpwa/"),
            },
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
        self.connector
            .clone()
            .unwrap_or_else(Self::default_connector)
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
    let uses_managed = new.uses_managed();
    *cell().write().unwrap() = new;
    if uses_managed {
        if let Err(e) = crate::launcher::sync_managed_launcher_env() {
            eprintln!("cannot sync managed launcher env: {e}");
        }
    }
}

/// Stores the native update check cache without touching launcher settings.
pub fn set_native_update_check(checked_at: u64, latest_version: Option<String>) {
    let mut new = get();
    new.native_checked_at = Some(checked_at);
    new.native_latest_version = latest_version;
    if let Err(e) = new.save() {
        eprintln!("cannot save settings: {e}");
    }
    *cell().write().unwrap() = new;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_scale_is_clamped() {
        assert_eq!(Settings::default().text_scale_percent(), 100);
        assert_eq!(
            Settings {
                text_scale: Some(10),
                ..Default::default()
            }
            .text_scale_percent(),
            50
        );
        assert_eq!(
            Settings {
                text_scale: Some(500),
                ..Default::default()
            }
            .text_scale_percent(),
            200
        );
        assert_eq!(
            Settings {
                text_scale: Some(125),
                ..Default::default()
            }
            .text_scale_percent(),
            125
        );
    }

    #[test]
    fn launch_command_is_trimmed_and_empty_is_none() {
        let empty = Settings {
            launch_command: Some("   ".to_string()),
            ..Default::default()
        };
        assert_eq!(empty.launch_command(), None);

        let custom = Settings {
            launch_command: Some(" /path/launcher --flag ".to_string()),
            ..Default::default()
        };
        assert_eq!(custom.launch_command(), Some("/path/launcher --flag"));
        assert!(custom.rewrites_launchers());
    }

    #[test]
    fn explicit_paths_override_defaults() {
        let settings = Settings {
            data_dir: Some(PathBuf::from("/tmp/data")),
            sys_dir: Some(PathBuf::from("/tmp/sys")),
            connector: Some(PathBuf::from("/tmp/connector")),
            ..Default::default()
        };
        assert_eq!(settings.data_dir(), PathBuf::from("/tmp/data"));
        assert_eq!(settings.data_dir_override(), Some(Path::new("/tmp/data")));
        assert_eq!(settings.sys_dir(), PathBuf::from("/tmp/sys"));
        assert_eq!(settings.sys_dir_override(), Some(Path::new("/tmp/sys")));
        assert_eq!(
            settings.config_file(),
            PathBuf::from("/tmp/data/config.json")
        );
        assert_eq!(settings.connector_path(), PathBuf::from("/tmp/connector"));

        let defaults = Settings::default();
        assert_eq!(defaults.data_dir_override(), None);
        assert_eq!(defaults.sys_dir_override(), None);
    }
}
