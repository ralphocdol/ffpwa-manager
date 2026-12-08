//! Rewrites firefoxpwa's launchers so the host can run them from the Flatpak sandbox.
//! Flatpak only. Call after InstallSite / UpdateSite.

use std::{env, fs, path::{Path, PathBuf}};

const LAUNCH: &str = "flatpak run --command=firefoxpwa io.github.ralphocdol.ffpwamanager";

fn xdg(var: &str, fallback: &str) -> PathBuf {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(fallback))
}

pub fn rewrite_launcher(ulid: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");

    // The launcher firefoxpwa wrote; it must exist.
    patch(&xdg("XDG_DATA_HOME", ".local/share").join("applications").join(&file))?;

    // Copy made when "launch on login" is enabled; optional.
    let autostart = xdg("XDG_CONFIG_HOME", ".config").join("autostart").join(&file);
    if autostart.exists() {
        patch(&autostart)?;
    }
    Ok(())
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
    if let Some(rest) = line.strip_prefix("Exec=") {
        if let Some((_, args)) = rest.split_once(" site launch ") {
            return format!("Exec={LAUNCH} site launch {args}");
        }
    }
    line.to_string()
}