//! Rewrites firefoxpwa's launchers so the host can run them from the Flatpak sandbox.
//! Flatpak only. Call after InstallSite / UpdateSite.

use std::{env, fs, path::{Path, PathBuf}};

const APP_ID: &str = "io.github.ralphocdol.ffpwamanager";
const WMCLASS_PREFIX: &str = "io.github.ralphocdol.ffpwamanager.";
const LAUNCH: &str = "flatpak run --command=firefoxpwa io.github.ralphocdol.ffpwamanager";

fn xdg(var: &str, fallback: &str) -> PathBuf {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(fallback))
}

pub fn rewrite_launcher(ulid: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");
    let namespaced = format!("{WMCLASS_PREFIX}{file}");

    let applications = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    let launcher = applications.join(&file);
    let namespaced_launcher = applications.join(&namespaced);

    // The launcher firefoxpwa wrote; it must exist under one of the names.
    if launcher.exists() {
        patch(&launcher)?;
        // Keep the desktop file ID in sync with the namespaced StartupWMClass so
        // GNOME Shell accepts the sandboxed app ID prefix.
        fs::rename(&launcher, &namespaced_launcher)
            .map_err(|e| format!("{}: {e}", launcher.display()))?;
    } else if namespaced_launcher.exists() {
        patch(&namespaced_launcher)?;
    } else {
        return Err(format!("{}: not found", launcher.display()));
    }

    // Copy made when "launch on login" is enabled; optional.
    let autostart = xdg("XDG_CONFIG_HOME", ".config").join("autostart").join(&file);
    if autostart.exists() {
        patch(&autostart)?;
    }
    let namespaced_autostart = xdg("XDG_CONFIG_HOME", ".config").join("autostart").join(&namespaced);
    if namespaced_autostart.exists() {
        patch(&namespaced_autostart)?;
    }
    Ok(())
}

pub fn remove_launcher(ulid: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");
    let namespaced = format!("{WMCLASS_PREFIX}{file}");

    for dir in [
        xdg("XDG_DATA_HOME", ".local/share").join("applications"),
        xdg("XDG_CONFIG_HOME", ".config").join("autostart"),
    ] {
        for name in [&file, &namespaced] {
            let path = dir.join(name);
            if path.exists() {
                fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
    }
    Ok(())
}

/// Patch PWAsForFirefox's userchrome so each web app's window identity is namespaced
/// under this Flatpak app ID.
pub fn patch_system_integration() -> Result<(), String> {
    let Some(path) = system_integration_path() else { return Ok(()) };
    let old = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = old
        .lines()
        .map(fix_system_integration_line)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    if new != old {
        fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn system_integration_path() -> Option<PathBuf> {
    let relative = Path::new("userchrome/profile/chrome/pwa/utils/systemIntegration.sys.mjs");
    let flatpak_id = env::var("FLATPAK_ID").unwrap_or_else(|_| APP_ID.to_string());
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();

    [
        crate::settings::get().sys_dir().join(relative),
        home.join(".var/app")
            .join(&flatpak_id)
            .join("firefoxpwa")
            .join("share/firefoxpwa")
            .join(relative),
        home.join(".var/app")
            .join(&flatpak_id)
            .join("data/share/firefoxpwa")
            .join(relative),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn patch(path: &Path) -> Result<(), String> {
    let old = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = old.lines().map(fix_line).collect::<Vec<_>>().join("\n") + "\n";
    if new != old {
        fs::write(path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn fix_line(line: &str) -> String {
    if let Some(rest) = line.strip_prefix("StartupWMClass=")
        && rest.starts_with("FFPWA-")
    {
        return format!("StartupWMClass={WMCLASS_PREFIX}{rest}");
    }
    if let Some(rest) = line.strip_prefix("Exec=") {
        if let Some((_, args)) = rest.split_once(" site launch ") {
            return format!("Exec={LAUNCH} site launch {args}");
        }
    }
    line.to_string()
}

fn fix_system_integration_line(line: &str) -> String {
    if line.contains("setAttribute('windowclass'") || line.contains("setAttribute('windowname'") {
        return line.replace(
            "`FFPWA-${site.ulid}`",
            &format!("`{WMCLASS_PREFIX}FFPWA-${{site.ulid}}`"),
        );
    }
    line.to_string()
}
