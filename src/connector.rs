use serde_json::{Value, json};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

pub fn call(cmd: &str, params: Value) -> Result<Value, String> {
    let request = if params.is_null() {
        json!({ "cmd": cmd })
    } else {
        json!({ "cmd": cmd, "params": params })
    };
    let body = serde_json::to_vec(&request).map_err(|e| e.to_string())?;

    let settings = crate::settings::get();
    let mut command = Command::new(settings.connector_path());
    if settings.uses_managed() {
        command.env("FFPWA_USERDATA", settings.data_dir());
        command.env("FFPWA_SYSDATA", settings.sys_dir());
    } else {
        if let Some(dir) = settings.data_dir_override() {
            command.env("FFPWA_USERDATA", dir);
        }
        if let Some(dir) = settings.sys_dir_override() {
            command.env("FFPWA_SYSDATA", dir);
        }
    }
    clean_appimage_env(&mut command);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start firefoxpwa-connector: {e}"))?;

    {
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        stdin
            .write_all(&(body.len() as u32).to_ne_bytes())
            .map_err(|e| e.to_string())?;
        stdin.write_all(&body).map_err(|e| e.to_string())?;
    } // stdin closes here

    let mut stdout = child.stdout.take().ok_or("no stdout")?;
    let mut len = [0u8; 4];
    stdout.read_exact(&mut len).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; u32::from_ne_bytes(len) as usize];
    stdout.read_exact(&mut buf).map_err(|e| e.to_string())?;
    let _ = child.wait();

    let response: Value = serde_json::from_slice(&buf).map_err(|e| e.to_string())?;
    if response["type"] == "Error" {
        let message = response["data"].as_str().unwrap_or("unknown error");
        return Err(format!("firefoxpwa: {message}"));
    }
    Ok(response)
}

pub fn update_profile(
    id: &str,
    name: Option<String>,
    description: Option<String>,
) -> Result<(), String> {
    call(
        "UpdateProfile",
        json!({ "id": id, "name": name, "description": description }),
    )?;
    Ok(())
}

/// Returns the ULID of the newly created profile.
pub fn create_profile(name: Option<String>, description: Option<String>) -> Result<String, String> {
    let response = call(
        "CreateProfile",
        json!({ "name": name, "description": description }),
    )?;
    response["data"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "firefoxpwa: no profile id in response".to_string())
}

#[derive(Debug, Clone)]
pub struct SiteUpdate {
    pub id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub start_url: Option<String>,
    pub icon_url: Option<String>,
    pub categories: Option<Vec<String>>,
    pub keywords: Option<Vec<String>>,
    pub launch_on_login: bool,
    pub launch_on_browser: bool,
    pub update_manifest: bool,
    pub update_icons: bool,
}

pub fn update_site(u: SiteUpdate) -> Result<(), String> {
    call(
        "UpdateSite",
        json!({
            "id": u.id,
            "name": u.name,
            "description": u.description,
            "start_url": u.start_url,
            "icon_url": u.icon_url,
            "categories": u.categories,
            "keywords": u.keywords,
            "launch_on_login": u.launch_on_login,
            "launch_on_browser": u.launch_on_browser,
            "update_manifest": u.update_manifest,
            "update_icons": u.update_icons,
        }),
    )?;
    let settings = crate::settings::get();
    if settings.rewrites_launchers() {
        crate::launcher::rewrite_launcher(&u.id)?;
    }
    if crate::runtime::runtime() == crate::runtime::Runtime::Flatpak {
        crate::launcher::patch_system_integration()?;
    } else {
        crate::launcher::apply_sandbox_identity(Some(&u.id))?;
    }
    Ok(())
}

/// Refreshes manifests/icons and re-registers every installed web app with the system.
pub fn update_all_sites(update_manifest: bool, update_icons: bool) -> Result<(), String> {
    call(
        "UpdateAllSites",
        json!({ "update_manifest": update_manifest, "update_icons": update_icons }),
    )?;
    let settings = crate::settings::get();
    if settings.rewrites_launchers()
        || crate::runtime::runtime() == crate::runtime::Runtime::Flatpak
    {
        // Re-registering rewrites the launchers, so restore the app's own
        // managed/custom/Flatpak launch commands afterwards.
        for app in crate::profiles::load().1 {
            crate::launcher::rewrite_launcher(&app.ulid)?;
        }
    }
    if crate::runtime::runtime() == crate::runtime::Runtime::Flatpak {
        crate::launcher::patch_system_integration()?;
    } else {
        crate::launcher::apply_sandbox_identity(None)?;
    }
    Ok(())
}

/// Patches all profiles and, optionally, the runtime with the installed firefoxpwa.
pub fn patch_all_profiles(patch_runtime: bool, patch_profiles: bool) -> Result<(), String> {
    call(
        "PatchAllProfiles",
        json!({ "patch_runtime": patch_runtime, "patch_profiles": patch_profiles }),
    )?;
    Ok(())
}

pub fn uninstall_site(id: &str) -> Result<(), String> {
    call("UninstallSite", json!({ "id": id }))?;
    if crate::settings::get().rewrites_launchers() {
        crate::launcher::remove_launcher(id)?;
    }
    Ok(())
}

pub struct SiteInstall {
    pub manifest_url: String,
    pub document_url: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub start_url: Option<String>,
    pub icon_url: Option<String>,
    pub categories: Option<Vec<String>>,
    pub keywords: Option<Vec<String>>,
    pub profile: String,
    pub launch_on_login: bool,
    pub launch_on_browser: bool,
}

/// Returns the ULID of the newly installed web app.
pub fn install_site(s: SiteInstall) -> Result<String, String> {
    let response = call(
        "InstallSite",
        json!({
            "manifest_url": s.manifest_url,
            "document_url": s.document_url,
            "name": s.name,
            "description": s.description,
            "start_url": s.start_url,
            "icon_url": s.icon_url,
            "categories": s.categories,
            "keywords": s.keywords,
            "profile": s.profile,
            "launch_on_login": s.launch_on_login,
            "launch_on_browser": s.launch_on_browser,
        }),
    )?;
    let id = response["data"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "firefoxpwa: no web app id in response".to_string())?;
    let settings = crate::settings::get();
    if settings.rewrites_launchers() {
        crate::launcher::rewrite_launcher(&id)?;
    }
    if crate::runtime::runtime() == crate::runtime::Runtime::Flatpak {
        crate::launcher::patch_system_integration()?;
    } else {
        crate::launcher::apply_sandbox_identity(Some(&id))?;
    }
    Ok(id)
}

pub fn get_config() -> Result<Value, String> {
    let response = call("GetConfig", Value::Null)?;
    Ok(response["data"].clone())
}

/// Replaces the whole config block, so pass the complete object from get_config.
pub fn set_config(config: Value) -> Result<(), String> {
    call("SetConfig", config)?;
    Ok(())
}

pub fn system_versions() -> Result<(Option<String>, Option<String>), String> {
    let response = call("GetSystemVersions", Value::Null)?;
    let get = |key: &str| response["data"][key].as_str().map(str::to_string);
    Ok((get("firefoxpwa"), get("firefox")))
}

/// Downloads the unmodified Mozilla Firefox and installs it as firefoxpwa's runtime.
pub fn install_runtime(link: bool) -> Result<(), String> {
    if link {
        call("InstallRuntime", json!({ "link": true }))?;
    } else {
        call("InstallRuntime", Value::Null)?;
    }
    Ok(())
}

/// Uninstalls/removes the Firefox runtime (including linked runtimes).
pub fn uninstall_runtime() -> Result<(), String> {
    call("UninstallRuntime", Value::Null)?;
    Ok(())
}

/// AppImage launchers change the environment for the bundled libraries.
/// The connector launches Firefox, so it must not inherit those changes.
pub(crate) fn clean_appimage_env(command: &mut Command) {
    let Some(appdir) = std::env::var_os("APPDIR") else {
        return;
    };
    let appdir = appdir.to_string_lossy().to_string();

    for key in [
        "GTK_THEME",
        "GDK_BACKEND",
        "GTK_DATA_PREFIX",
        "GTK_EXE_PREFIX",
        "GTK_PATH",
        "GTK_IM_MODULE_FILE",
        "GDK_PIXBUF_MODULE_FILE",
        "GSETTINGS_SCHEMA_DIR",
        "GI_TYPELIB_PATH",
        "APPDIR",
        "APPIMAGE",
        "ARGV0",
        "OWD",
    ] {
        command.env_remove(key);
    }

    for key in ["LD_LIBRARY_PATH", "XDG_DATA_DIRS", "PATH"] {
        if let Some(value) = std::env::var_os(key) {
            let kept: Vec<String> = value
                .to_string_lossy()
                .split(':')
                .filter(|p| !p.is_empty() && !p.starts_with(&appdir))
                .map(str::to_string)
                .collect();
            if kept.is_empty() {
                command.env_remove(key);
            } else {
                command.env(key, kept.join(":"));
            }
        }
    }
}

pub fn remove_profile(id: &str) -> Result<(), String> {
    call("RemoveProfile", json!({ "id": id }))?;
    Ok(())
}

pub fn launch_site(id: &str) -> Result<(), String> {
    // A launcher command may sandbox the app, and the AppImage is its own
    // launcher. Going through the desktop entry from here would nest a second
    // sandbox/AppImage, so launch it in this sandbox instead.
    if crate::runtime::runtime() == crate::runtime::Runtime::AppImage
        || crate::settings::get().launch_command().is_some()
    {
        call("LaunchSite", json!({ "id": id }))?;
        return Ok(());
    }

    // Launch through the desktop entry so the desktop environment can match the
    // app (icon/app_id) and the web app is not tied to this process's lifetime.
    let desktop_id = format!("FFPWA-{id}.desktop");
    let mut tried = false;
    let mut last_err = None;

    for (program, args) in [
        ("gio", vec!["launch".to_string(), desktop_id.clone()]),
        ("gtk-launch", vec![format!("FFPWA-{id}")]),
    ] {
        let mut command = Command::new(program);
        command.args(&args);
        clean_appimage_env(&mut command);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            unsafe extern "C" {
                fn setsid() -> i32;
            }
            unsafe {
                command.pre_exec(|| {
                    // Detach so closing the manager doesn't take the app with it.
                    setsid();
                    Ok(())
                });
            }
        }

        match command.output() {
            Ok(out) if out.status.success() => return Ok(()),
            Ok(out) => {
                tried = true;
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                last_err = Some(if stderr.is_empty() {
                    format!("{program} failed to launch {desktop_id}")
                } else {
                    stderr
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                last_err = Some(format!("cannot start {program}: {e}"));
            }
            Err(e) => {
                tried = true;
                last_err = Some(format!("cannot start {program}: {e}"));
                break;
            }
        }
    }

    // Fallback to the connector protocol.
    if tried || last_err.is_some() {
        if call("LaunchSite", json!({ "id": id })).is_ok() {
            return Ok(());
        }
    }

    Err(last_err.unwrap_or_else(|| "failed to launch web app".to_string()))
}
