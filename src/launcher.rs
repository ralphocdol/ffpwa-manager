//! Rewrites firefoxpwa's launchers so managed/native and Flatpak installs can be launched.
//! - Flatpak: namespaces WMClass/desktop file and rewrites Exec to the flatpak command.
//! - Native Managed: rewrites Exec to an app-owned wrapper script that applies configured dirs.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

const APP_ID: &str = "io.github.ralphocdol.ffpwamanager";
const WMCLASS_PREFIX: &str = "io.github.ralphocdol.ffpwamanager.";
const FLATPAK_LAUNCH: &str = "flatpak run --command=firefoxpwa io.github.ralphocdol.ffpwamanager";

fn xdg(var: &str, fallback: &str) -> PathBuf {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(fallback))
}

fn sh_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

/// Writes/updates the managed launcher wrapper and env file used by desktop Exec= entries.
pub fn sync_managed_launcher_env() -> Result<(), String> {
    let settings = crate::settings::get();
    let root = crate::settings::managed_root();
    let bin_dir = root.join("bin");
    fs::create_dir_all(&bin_dir).map_err(|e| format!("{}: {e}", bin_dir.display()))?;

    let env_file = settings.managed_launcher_env_file();
    let env_contents = format!(
        "FFPWA_SYSDATA={}\nFFPWA_USERDATA={}\n",
        sh_single_quote(&settings.sys_dir().to_string_lossy()),
        sh_single_quote(&settings.data_dir().to_string_lossy()),
    );
    fs::write(&env_file, env_contents).map_err(|e| format!("{}: {e}", env_file.display()))?;

    let wrapper = settings.managed_launcher();
    let script = format!(
        "#!/bin/sh\n# Managed by ffpwa-manager. Do not hand-edit.\nBASE={}\nENV_FILE={}\n[ -f \"$ENV_FILE\" ] && . \"$ENV_FILE\"\nexport FFPWA_SYSDATA FFPWA_USERDATA\nexec \"$BASE/bin/firefoxpwa\" \"$@\"\n",
        sh_single_quote(&root.to_string_lossy()),
        sh_single_quote(&env_file.to_string_lossy()),
    );
    fs::write(&wrapper, script).map_err(|e| format!("{}: {e}", wrapper.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&wrapper)
            .map_err(|e| format!("{}: {e}", wrapper.display()))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&wrapper, perms).map_err(|e| format!("{}: {e}", wrapper.display()))?;
    }
    Ok(())
}

pub fn rewrite_launcher(ulid: &str) -> Result<(), String> {
    let settings = crate::settings::get();
    let runtime = crate::runtime::runtime();
    if runtime == crate::runtime::Runtime::Flatpak {
        return rewrite_launcher_flatpak(ulid);
    }
    if let Some(command) = settings.launch_command() {
        return rewrite_launcher_managed(ulid, command);
    }
    if runtime == crate::runtime::Runtime::AppImage
        && let Some(command) = self_launcher()
    {
        return rewrite_launcher_managed(ulid, &command);
    }
    if settings.uses_managed() {
        sync_managed_launcher_env()?;
        let launcher = settings.managed_launcher();
        return rewrite_launcher_managed(ulid, &launcher.to_string_lossy());
    }
    Ok(())
}

/// The running app itself, quoted for a desktop entry `Exec=` line.
pub fn self_launcher() -> Option<String> {
    let path = ["APPIMAGE", "ARGV0"]
        .into_iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .find(|path| path.is_absolute() && !path.as_os_str().is_empty())
        .or_else(|| env::current_exe().ok());
    path.map(|path| exec_quote(&path.to_string_lossy()))
}

/// Some sandboxes give every launched app the same app/window identity.
/// When that happens, web app windows can be grouped together or lose their
/// icons. Namespace each web app under this app's ID so the compositor can
/// match the right desktop entry.
fn sandboxed_app_id() -> Option<String> {
    let settings = crate::settings::get();
    match settings.sandbox_preset() {
        "custom" => settings.sandbox_app_id().map(str::to_string),
        "appmanager" => settings
            .sandbox_app_id()
            .map(str::to_string),
        _ => None,
    }
}

/// Applies a sandbox window identity prefix to web app windows.
/// When no sandbox identity is configured, restores the default identity.
pub fn apply_sandbox_identity(ulid: Option<&str>) -> Result<(), String> {
    if crate::runtime::runtime() == crate::runtime::Runtime::Flatpak {
        return Ok(());
    }
    let Some(sandbox_id) = sandboxed_app_id() else {
        patch_system_integration_with("")
            .map_err(|e| format!("could not patch the web app window identity: {e}"))?;
        return restore_sandboxed_launchers(ulid);
    };

    patch_system_integration_with(&format!("{sandbox_id}."))
        .map_err(|e| format!("could not patch the web app window identity: {e}"))?;

    match ulid {
        Some(ulid) => ensure_sandboxed_launcher(&sandbox_id, ulid),
        None => {
            for app in crate::profiles::load().1 {
                ensure_sandboxed_launcher(&sandbox_id, &app.ulid)?;
            }
            Ok(())
        }
    }
}

fn restore_sandboxed_launchers(ulid: Option<&str>) -> Result<(), String> {
    match ulid {
        Some(ulid) => restore_sandboxed_launcher(ulid),
        None => {
            for app in crate::profiles::load().1 {
                restore_sandboxed_launcher(&app.ulid)?;
            }
            Ok(())
        }
    }
}

fn restore_sandboxed_launcher(ulid: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");
    let suffix = format!(".FFPWA-{ulid}.desktop");
    let applications = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    let plain = applications.join(&file);

    if let Ok(entries) = fs::read_dir(&applications) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if name == file || !name.ends_with(&suffix) {
                continue;
            }
            patch_sandboxed_launcher(&path, "")?;
            if !plain.exists() {
                fs::rename(&path, &plain)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            } else {
                let _ = fs::remove_file(&path);
            }
        }
    }
    if plain.exists() {
        patch_sandboxed_launcher(&plain, "")?;
    }

    let autostart = xdg("XDG_CONFIG_HOME", ".config").join("autostart");
    if let Ok(entries) = fs::read_dir(&autostart) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if name == file || !name.ends_with(&suffix) {
                continue;
            }
            patch_sandboxed_launcher(&path, "")?;
            let _ = fs::remove_file(&path);
        }
    }
    let plain_autostart = autostart.join(&file);
    if plain_autostart.exists() {
        patch_sandboxed_launcher(&plain_autostart, "")?;
    }
    Ok(())
}

/// Rewrites the web app's desktop entry so its window class matches the
/// sandboxed window identity, the same way the Flatpak launcher is handled.
fn ensure_sandboxed_launcher(sandbox_id: &str, ulid: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");
    let namespaced = format!("{sandbox_id}.{file}");
    let applications = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    let launcher = applications.join(&file);
    let namespaced_launcher = applications.join(&namespaced);

    if launcher.exists() {
        patch_sandboxed_launcher(&launcher, sandbox_id)?;
        if launcher != namespaced_launcher {
            fs::rename(&launcher, &namespaced_launcher)
                .map_err(|e| format!("{}: {e}", launcher.display()))?;
        }
    } else if namespaced_launcher.exists() {
        patch_sandboxed_launcher(&namespaced_launcher, sandbox_id)?;
    } else {
        // Migrate a previously namespaced copy (e.g. from the default app ID).
        let old = applications.join(format!("{WMCLASS_PREFIX}{file}"));
        if old.exists() {
            patch_sandboxed_launcher(&old, sandbox_id)?;
            if old != namespaced_launcher {
                fs::rename(&old, &namespaced_launcher)
                    .map_err(|e| format!("{}: {e}", old.display()))?;
            }
        } else {
            return Ok(());
        }
    }

    let autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(&file);
    let namespaced_autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(&namespaced);
    if autostart.exists() {
        patch_sandboxed_launcher(&autostart, sandbox_id)?;
    }
    if namespaced_autostart.exists() {
        patch_sandboxed_launcher(&namespaced_autostart, sandbox_id)?;
    }
    let old_autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(format!("{WMCLASS_PREFIX}{file}"));
    if old_autostart.exists() {
        patch_sandboxed_launcher(&old_autostart, sandbox_id)?;
    }
    Ok(())
}

/// Quotes a value for the Exec key of a desktop entry.
pub fn exec_quote(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('`', "\\`")
            .replace('$', "\\$")
            .replace('%', "%%")
    )
}

/// Turns a multi-line launcher prefix into the single line `Exec=` requires.
/// A trailing backslash is treated as a shell-style line continuation.
fn normalize_launcher_command(command: &str) -> String {
    command
        .lines()
        .map(|line| {
            let line = line.trim();
            line.strip_suffix('\\').unwrap_or(line).trim_end()
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn rewrite_launcher_managed(ulid: &str, launcher_cmd: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");
    let namespaced = format!("{WMCLASS_PREFIX}{file}");
    let applications = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    let launcher = applications.join(&file);
    let namespaced_launcher = applications.join(&namespaced);

    let target = if launcher.exists() {
        &launcher
    } else if namespaced_launcher.exists() {
        &namespaced_launcher
    } else {
        return Err(format!("{}: not found", launcher.display()));
    };
    patch_managed(target, launcher_cmd)?;

    let autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(&file);
    let namespaced_autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(&namespaced);
    if autostart.exists() {
        patch_managed(&autostart, launcher_cmd)?;
    }
    if namespaced_autostart.exists() {
        patch_managed(&namespaced_autostart, launcher_cmd)?;
    }
    Ok(())
}

fn rewrite_launcher_flatpak(ulid: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");
    let namespaced = format!("{WMCLASS_PREFIX}{file}");

    let applications = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    let launcher = applications.join(&file);
    let namespaced_launcher = applications.join(&namespaced);

    // The launcher firefoxpwa wrote; it must exist under one of the names.
    if launcher.exists() {
        patch_flatpak(&launcher)?;
        // Keep the desktop file ID in sync with the namespaced StartupWMClass so
        // GNOME Shell accepts the sandboxed app ID prefix.
        fs::rename(&launcher, &namespaced_launcher)
            .map_err(|e| format!("{}: {e}", launcher.display()))?;
    } else if namespaced_launcher.exists() {
        patch_flatpak(&namespaced_launcher)?;
    } else {
        return Err(format!("{}: not found", launcher.display()));
    }

    // Copy made when "launch on login" is enabled; optional.
    let autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(&file);
    if autostart.exists() {
        patch_flatpak(&autostart)?;
    }
    let namespaced_autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(&namespaced);
    if namespaced_autostart.exists() {
        patch_flatpak(&namespaced_autostart)?;
    }
    Ok(())
}

pub fn remove_launcher(ulid: &str) -> Result<(), String> {
    // firefoxpwa removes its own FFPWA-<ulid>.desktop when a web app is
    // uninstalled. Only clean up the namespaced copies this app created for
    // sandbox window identity.
    let suffix = format!(".FFPWA-{ulid}.desktop");

    for dir in [
        xdg("XDG_DATA_HOME", ".local/share").join("applications"),
        xdg("XDG_CONFIG_HOME", ".config").join("autostart"),
    ] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(&suffix))
            {
                fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
    }
    Ok(())
}

/// Patch PWAsForFirefox's userchrome so each web app's window identity is namespaced
/// under this Flatpak app ID.
pub fn patch_system_integration() -> Result<(), String> {
    patch_system_integration_with(WMCLASS_PREFIX)
}

fn patch_system_integration_with(prefix: &str) -> Result<(), String> {
    let Some(path) = system_integration_path() else {
        return Ok(());
    };
    let old = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = old
        .lines()
        .map(|line| fix_system_integration_line(line, prefix))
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

fn patch_flatpak(path: &Path) -> Result<(), String> {
    let old = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = old
        .lines()
        .map(fix_flatpak_line)
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    if new != old {
        fs::write(path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn patch_managed(path: &Path, launcher_cmd: &str) -> Result<(), String> {
    let launcher_cmd = normalize_launcher_command(launcher_cmd);
    let old = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = old
        .lines()
        .map(|line| fix_managed_line(line, &launcher_cmd))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    if new != old {
        fs::write(path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn patch_sandboxed_launcher(path: &Path, sandbox_id: &str) -> Result<(), String> {
    let old = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = old
        .lines()
        .map(|line| fix_sandboxed_line(line, sandbox_id))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    if new != old {
        fs::write(path, new).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn fix_flatpak_line(line: &str) -> String {
    if let Some(rest) = line.strip_prefix("StartupWMClass=")
        && rest.starts_with("FFPWA-")
    {
        return format!("StartupWMClass={WMCLASS_PREFIX}{rest}");
    }
    if let Some(rest) = line.strip_prefix("Exec=") {
        if let Some((_, args)) = rest.split_once(" site launch ") {
            return format!("Exec={FLATPAK_LAUNCH} site launch {args}");
        }
    }
    line.to_string()
}

fn fix_managed_line(line: &str, launcher_cmd: &str) -> String {
    if let Some(rest) = line.strip_prefix("Exec=") {
        if let Some((_, args)) = rest.split_once(" site launch ") {
            return format!("Exec={launcher_cmd} site launch {args}");
        }
    }
    line.to_string()
}

fn fix_sandboxed_line(line: &str, sandbox_id: &str) -> String {
    if let Some(rest) = line.strip_prefix("StartupWMClass=") {
        let id = rest
            .strip_prefix("FFPWA-")
            .or_else(|| rest.rsplit_once(".FFPWA-").map(|(_, id)| id));
        if let Some(id) = id {
            if sandbox_id.is_empty() {
                return format!("StartupWMClass=FFPWA-{id}");
            }
            return format!("StartupWMClass={sandbox_id}.FFPWA-{id}");
        }
    }
    line.to_string()
}

fn fix_system_integration_line(line: &str, prefix: &str) -> String {
    const IDENTITY: &str = "FFPWA-${site.ulid}";

    if !(line.contains("setAttribute('windowclass'") || line.contains("setAttribute('windowname'"))
    {
        return line.to_string();
    }
    let Some(identity) = line.find(IDENTITY) else {
        return line.to_string();
    };
    let Some(open) = line[..identity].rfind('`') else {
        return line.to_string();
    };
    let Some(close) = line[identity..].find('`').map(|offset| identity + offset) else {
        return line.to_string();
    };

    format!("{}{prefix}{IDENTITY}{}", &line[..open + 1], &line[close..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_quotes_shell_values() {
        assert_eq!(sh_single_quote(""), "''");
        assert_eq!(sh_single_quote("plain"), "'plain'");
        assert_eq!(sh_single_quote("a'b"), "'a'\"'\"'b'");
    }

    #[test]
    fn flatpak_lines_are_namespaced() {
        assert_eq!(
            fix_flatpak_line("StartupWMClass=FFPWA-abc"),
            "StartupWMClass=io.github.ralphocdol.ffpwamanager.FFPWA-abc"
        );
        assert_eq!(
            fix_flatpak_line("Exec=/usr/bin/firefoxpwa site launch abc --url https://x"),
            "Exec=flatpak run --command=firefoxpwa io.github.ralphocdol.ffpwamanager site launch abc --url https://x"
        );
        assert_eq!(
            fix_flatpak_line("Exec=/usr/bin/firefoxpwa"),
            "Exec=/usr/bin/firefoxpwa"
        );
        assert_eq!(fix_flatpak_line("Name=Example"), "Name=Example");
        assert_eq!(
            fix_flatpak_line("StartupWMClass=Other"),
            "StartupWMClass=Other"
        );
    }

    #[test]
    fn managed_lines_use_the_wrapper() {
        let cmd = "/home/user/.local/share/ffpwa-manager/firefoxpwa/bin/run-firefoxpwa";
        assert_eq!(
            fix_managed_line("Exec=/usr/bin/firefoxpwa site launch abc", cmd),
            "Exec=/home/user/.local/share/ffpwa-manager/firefoxpwa/bin/run-firefoxpwa site launch abc"
        );
        assert_eq!(
            fix_managed_line("Exec=/usr/bin/firefoxpwa", cmd),
            "Exec=/usr/bin/firefoxpwa"
        );
        assert_eq!(fix_managed_line("Icon=abc", cmd), "Icon=abc");
    }

    #[test]
    fn managed_lines_accept_a_custom_launcher() {
        let cmd = "/opt/sandbox-run --id=abc \"--target=/opt/FFPWA Manager\" --";
        assert_eq!(
            fix_managed_line(
                "Exec=/usr/bin/firefoxpwa site launch abc --protocol %u",
                cmd
            ),
            format!("Exec={cmd} site launch abc --protocol %u")
        );
    }

    #[test]
    fn exec_values_are_quoted_for_desktop_entries() {
        assert_eq!(exec_quote("/opt/FFPWA Manager"), "\"/opt/FFPWA Manager\"");
        assert_eq!(exec_quote("a\"b`c$d\\e%f"), "\"a\\\"b\\`c\\$d\\\\e%%f\"");
    }

    #[test]
    fn multiline_launcher_prefixes_become_one_exec_line() {
        let command =
            "  /opt/sandbox-run \\\n    --id=abc \\\n    \"--target=/opt/FFPWA Manager\" --\n";
        assert_eq!(
            normalize_launcher_command(command),
            "/opt/sandbox-run --id=abc \"--target=/opt/FFPWA Manager\" --"
        );
    }

    #[test]
    fn system_integration_window_identity_is_namespaced() {
        for attribute in ["windowclass", "windowname"] {
            let line = format!("site.setAttribute('{attribute}', `FFPWA-${{site.ulid}}`);");
            assert_eq!(
                fix_system_integration_line(&line, WMCLASS_PREFIX),
                format!(
                    "site.setAttribute('{attribute}', `io.github.ralphocdol.ffpwamanager.FFPWA-${{site.ulid}}`);"
                )
            );
            let line = format!(
                "site.setAttribute('{attribute}', `io.github.ralphocdol.ffpwamanager.FFPWA-${{site.ulid}}`);"
            );
            assert_eq!(
                fix_system_integration_line(&line, "com.example.sandbox.FFPWA_Manager."),
                format!(
                    "site.setAttribute('{attribute}', `com.example.sandbox.FFPWA_Manager.FFPWA-${{site.ulid}}`);"
                )
            );
        }
        assert_eq!(
            fix_system_integration_line("const x = 1;", WMCLASS_PREFIX),
            "const x = 1;"
        );
    }

    #[test]
    fn sandboxed_lines_rewrite_startupwmclass() {
        assert_eq!(
            fix_sandboxed_line("StartupWMClass=FFPWA-abc", "io.github.ralphocdol.ffpwamanager"),
            "StartupWMClass=io.github.ralphocdol.ffpwamanager.FFPWA-abc"
        );
        assert_eq!(
            fix_sandboxed_line(
                "StartupWMClass=old.prefix.FFPWA-abc",
                "io.github.ralphocdol.ffpwamanager"
            ),
            "StartupWMClass=io.github.ralphocdol.ffpwamanager.FFPWA-abc"
        );
        assert_eq!(fix_sandboxed_line("Name=Example", "io.github.ralphocdol.ffpwamanager"), "Name=Example");
    }
}
