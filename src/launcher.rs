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
    if crate::runtime::runtime() == crate::runtime::Runtime::Flatpak {
        return rewrite_launcher_flatpak(ulid);
    }
    if let Some(command) = settings.launch_command() {
        return rewrite_launcher_managed(ulid, command);
    }
    if settings.uses_managed() {
        sync_managed_launcher_env()?;
        let launcher = settings.managed_launcher();
        return rewrite_launcher_managed(ulid, &launcher.to_string_lossy());
    }
    Ok(())
}

/// The binary firefoxpwa's own launchers use on this system.
fn system_launcher_command() -> String {
    env::var_os("PATH")
        .and_then(|path| {
            env::split_paths(&path)
                .map(|dir| dir.join("firefoxpwa"))
                .find(|candidate| candidate.is_file())
        })
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|| "firefoxpwa".to_string())
}

/// Re-applies the configured launcher command to every installed web app.
pub fn apply_launcher_preference() -> Result<(), String> {
    let settings = crate::settings::get();
    // System mode with no custom command must undo a previously applied one.
    let restore = settings.launch_command().is_none() && !settings.uses_managed();
    let command = restore.then(system_launcher_command);

    for app in crate::profiles::load().1 {
        match &command {
            Some(command) => rewrite_launcher_managed(&app.ulid, command)?,
            None => rewrite_launcher(&app.ulid)?,
        }
    }
    Ok(())
}

/// The compositor tags every AppManager sandbox with this id. Web app windows
/// must present an identity that starts with it, or KWin/GNOME replace their
/// identity with the shared sandbox id.
fn appmanager_sandbox_id() -> Option<String> {
    let cache = PathBuf::from(env::var_os("XDG_CACHE_HOME")?);
    sandbox_id_from_cache(&cache)
}

fn sandbox_id_from_cache(cache: &Path) -> Option<String> {
    let sandbox = cache.parent()?;
    if sandbox.file_name()? != "sandbox" || sandbox.parent()?.file_name()? != "app-manager" {
        return None;
    }
    let id = cache.file_name()?.to_str()?;
    let name = id.strip_prefix("io.appmanager.sandboxed.")?;
    (!name.is_empty()).then(|| id.to_string())
}

/// Applies the running AppManager sandbox's identity to web app windows.
/// No-op outside such a sandbox.
pub fn apply_appmanager_identity(ulid: Option<&str>) -> Result<(), String> {
    if crate::runtime::runtime() == crate::runtime::Runtime::Flatpak {
        return Ok(());
    }
    let Some(sandbox_id) = appmanager_sandbox_id() else {
        return Ok(());
    };

    let userchrome = patch_system_integration_with(&format!("{sandbox_id}."));
    let launchers = match ulid {
        Some(ulid) => ensure_appmanager_launcher(&sandbox_id, ulid),
        None => {
            let mut result = Ok(());
            for app in crate::profiles::load().1 {
                if let Err(error) = ensure_appmanager_launcher(&sandbox_id, &app.ulid) {
                    result = Err(error);
                    break;
                }
            }
            result
        }
    };

    match (userchrome, launchers) {
        (Err(error), _) => Err(format!(
            "could not patch the web app window identity: {error}"
        )),
        (Ok(()), Err(error)) => Err(format!(
            "could not write the web app identity entry: {error}"
        )),
        (Ok(()), Ok(())) => Ok(()),
    }
}

/// Writes the hidden launcher the compositor uses to resolve this web app's
/// icon. firefoxpwa's own launcher stays untouched apart from its Exec line.
fn ensure_appmanager_launcher(sandbox_id: &str, ulid: &str) -> Result<(), String> {
    let applications = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    fs::create_dir_all(&applications).map_err(|e| format!("{}: {e}", applications.display()))?;

    let plain = applications.join(format!("FFPWA-{ulid}.desktop"));
    let name = desktop_value(&plain, "Name=").unwrap_or_else(|| format!("FFPWA-{ulid}"));
    let exec = desktop_value(&plain, "Exec=").unwrap_or_else(|| "true".to_string());
    let contents = hidden_launcher_contents(sandbox_id, ulid, &name, &exec);
    let path = applications.join(format!("{sandbox_id}.FFPWA-{ulid}.desktop"));

    if fs::read_to_string(&path).ok().as_deref() != Some(contents.as_str()) {
        fs::write(&path, contents).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn desktop_value(path: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    text.lines()
        .find_map(|line| line.strip_prefix(key))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn hidden_launcher_contents(sandbox_id: &str, ulid: &str, name: &str, exec: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nIcon=FFPWA-{ulid}\nStartupWMClass={sandbox_id}.FFPWA-{ulid}\nNoDisplay=true\nExec={exec}\n"
    )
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

fn rewrite_launcher_managed(ulid: &str, launcher_cmd: &str) -> Result<(), String> {
    let file = format!("FFPWA-{ulid}.desktop");
    let applications = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    let launcher = applications.join(&file);
    if !launcher.exists() {
        return Err(format!("{}: not found", launcher.display()));
    }
    patch_managed(&launcher, launcher_cmd)?;

    let autostart = xdg("XDG_CONFIG_HOME", ".config")
        .join("autostart")
        .join(&file);
    if autostart.exists() {
        patch_managed(&autostart, launcher_cmd)?;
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
    // Flatpak and AppManager window identity.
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
    let old = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let new = old
        .lines()
        .map(|line| fix_managed_line(line, launcher_cmd))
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
        let cmd = "/opt/AppManager sandbox-run --id=abc \"--target=/opt/FFPWA Manager\" --";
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
                fix_system_integration_line(&line, "io.appmanager.sandboxed.FFPWA_Manager."),
                format!(
                    "site.setAttribute('{attribute}', `io.appmanager.sandboxed.FFPWA_Manager.FFPWA-${{site.ulid}}`);"
                )
            );
        }
        assert_eq!(
            fix_system_integration_line("const x = 1;", WMCLASS_PREFIX),
            "const x = 1;"
        );
    }

    #[test]
    fn appmanager_sandbox_ids_come_from_the_cache_dir() {
        assert_eq!(
            sandbox_id_from_cache(Path::new(
                "/home/user/.cache/app-manager/sandbox/io.appmanager.sandboxed.FFPWA_Manager"
            ))
            .as_deref(),
            Some("io.appmanager.sandboxed.FFPWA_Manager")
        );
        assert_eq!(sandbox_id_from_cache(Path::new("/home/user/.cache")), None);
        assert_eq!(
            sandbox_id_from_cache(Path::new("/home/user/.cache/app-manager/sandbox/other")),
            None
        );
    }

    #[test]
    fn hidden_launcher_entries_match_the_sandbox_identity() {
        let entry = hidden_launcher_contents(
            "io.appmanager.sandboxed.FFPWA_Manager",
            "abc",
            "Example",
            "true",
        );
        assert!(entry.contains("Name=Example\n"));
        assert!(entry.contains("Icon=FFPWA-abc\n"));
        assert!(entry.contains("StartupWMClass=io.appmanager.sandboxed.FFPWA_Manager.FFPWA-abc\n"));
        assert!(entry.contains("NoDisplay=true\n"));
    }
}
