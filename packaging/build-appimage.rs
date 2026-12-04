use std::{
    env,
    error::Error,
    fs,
    path::{Path},
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const ID: &str = "io.github.ralphocdol.ffpwamanager";
const BIN: &str = "ffpwa-manager";

const LINUXDEPLOY_URL: &str =
    "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage";
const GTK_PLUGIN_URL: &str =
    "https://raw.githubusercontent.com/ralphocdol/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh";
const APPIMAGETOOL_URL: &str =
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage";

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut update_tools = false;
    let mut only_bare = false;
    let mut only_standard = false;

    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--update-tools" => update_tools = true,
            "--bare" => only_bare = true,
            "--standard" => only_standard = true,
            other => {
                eprintln!("Usage: build-appimage [--update-tools] [--bare | --standard]");
                return Err(format!("unknown argument: {other}").into());
            }
        }
    }

    // No flag (or both flags) builds both variants
    let both = only_bare == only_standard;
    let want_standard = both || only_standard;
    let want_bare = both || only_bare;

    // This executable is expected to live in <project>/packaging/.
    let executable = env::current_exe()?;
    let packaging_dir = executable
        .parent()
        .ok_or("could not determine packaging directory")?;
    let root = packaging_dir
        .parent()
        .ok_or("could not determine project root")?
        .canonicalize()?;
    env::set_current_dir(&root)?;

    check_requirements(&["cargo", "curl"])?;
    if want_standard {
        check_requirements(&["patchelf", "glib-compile-schemas"])?;
    }

    let tools = root.join("tools");

    if update_tools {
        remove_file_if_exists(&tools.join("linuxdeploy-x86_64.AppImage"))?;
        remove_file_if_exists(&tools.join("linuxdeploy-plugin-gtk.sh"))?;
        remove_file_if_exists(&tools.join("appimagetool-x86_64.AppImage"))?;
    }

    if want_standard {
        fetch(&tools, LINUXDEPLOY_URL, "linuxdeploy-x86_64.AppImage")?;
        fetch(&tools, GTK_PLUGIN_URL, "linuxdeploy-plugin-gtk.sh")?;
    }
    if want_bare {
        fetch(&tools, APPIMAGETOOL_URL, "appimagetool-x86_64.AppImage")?;
    }

    let version = read_package_version(&root.join("Cargo.toml"))?;
    let date = release_date()?;

    let build = root.join("build");
    fs::create_dir_all(&build)?;

    let desktop_template =
        fs::read_to_string(root.join("packaging").join(format!("{ID}.desktop")))?;
    let metainfo_template =
        fs::read_to_string(root.join("packaging").join(format!("{ID}.metainfo.xml")))?;

    fs::write(
        build.join(format!("{ID}.desktop")),
        desktop_template.replace("@VERSION@", &version),
    )?;
    fs::write(
        build.join(format!("{ID}.metainfo.xml")),
        metainfo_template
            .replace("@VERSION@", &version)
            .replace("@DATE@", &date),
    )?;

    run_command(
        Command::new("cargo").args(["build", "--release"]),
        "cargo build --release",
    )?;

    if update_tools {
      println!("Update tools completed.");
    } else {
      if want_standard {
          build_standard(&root, &build, &tools, &version)?;
      }
      if want_bare {
          build_bare(&root, &build, &tools, &version)?;
      }
      println!("AppImage packaging completed.");
    }
    Ok(())
}

/// Bundles GTK4, libadwaita and everything they need.
fn build_standard(root: &Path, build: &Path, tools: &Path, version: &str) -> Result<()> {
    let appdir = build.join("AppDir");
    remove_dir_if_exists(&appdir)?;

    let linuxdeploy = tools.join("linuxdeploy-x86_64.AppImage");
    let executable_path = root.join("target/release").join(BIN);
    let desktop_file = build.join(format!("{ID}.desktop"));
    let icon_file = root.join("packaging").join(format!("{ID}.svg"));
    let path = prepend_path(tools)?;

    let mut deploy = Command::new(&linuxdeploy);
    deploy
        .current_dir(root)
        .env("PATH", &path)
        .env("DEPLOY_GTK_VERSION", "4")
        .env("NO_STRIP", "1")
        .arg("--appdir")
        .arg(&appdir)
        .arg("--executable")
        .arg(&executable_path)
        .arg("--desktop-file")
        .arg(&desktop_file)
        .arg("--icon-file")
        .arg(&icon_file);
        // .args(["--plugin", "gtk"]);
    run_command(&mut deploy, "linuxdeploy GTK plugin")?;

    // The plugin forces GTK_THEME, and libadwaita then skips its own stylesheet.
    // let hook = appdir.join("apprun-hooks/linuxdeploy-plugin-gtk.sh");
    // if hook.exists() {
    //     let contents = fs::read_to_string(&hook)?;
    //     let filtered = contents
    //         .lines()
    //         .filter(|line| !line.contains("export GTK_THEME"))
    //         .collect::<Vec<_>>()
    //         .join("\n");
    //     let filtered = if contents.ends_with('\n') {
    //         format!("{filtered}\n")
    //     } else {
    //         filtered
    //     };
    //     fs::write(hook, filtered)?;
    // }

    let metainfo_destination = appdir
        .join("usr/share/metainfo")
        .join(format!("{ID}.metainfo.xml"));
    if let Some(parent) = metainfo_destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(
        build.join(format!("{ID}.metainfo.xml")),
        &metainfo_destination,
    )?;

    let mut output = Command::new(&linuxdeploy);
    output
        .current_dir(root)
        .env("PATH", &path)
        .env("DEPLOY_GTK_VERSION", "4")
        .env("NO_STRIP", "1")
        .env("LINUXDEPLOY_OUTPUT_VERSION", version)
        .arg("--appdir")
        .arg(&appdir)
        .args(["--output", "appimage"]);
    run_command(&mut output, "linuxdeploy AppImage output")?;

    Ok(())
}

/// Just the binary: GTK4 and libadwaita come from the system.
fn build_bare(root: &Path, build: &Path, tools: &Path, version: &str) -> Result<()> {
    let appdir = build.join("AppDir-bare");
    remove_dir_if_exists(&appdir)?;

    let bin_dir = appdir.join("usr/bin");
    fs::create_dir_all(&bin_dir)?;
    fs::copy(root.join("target/release").join(BIN), bin_dir.join(BIN))?;

    // AppRun simply starts the binary
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(format!("usr/bin/{BIN}"), appdir.join("AppRun"))?;
    }

    let desktop = build.join(format!("{ID}.desktop"));
    let metainfo = build.join(format!("{ID}.metainfo.xml"));
    let icon = root.join("packaging").join(format!("{ID}.svg"));

    // appimagetool wants the desktop file and icon at the top level...
    fs::copy(&desktop, appdir.join(format!("{ID}.desktop")))?;
    fs::copy(&icon, appdir.join(format!("{ID}.svg")))?;

    // ...and the usual install locations for desktop integration and AppStream
    let applications = appdir.join("usr/share/applications");
    let icons = appdir.join("usr/share/icons/hicolor/scalable/apps");
    let metainfo_dir = appdir.join("usr/share/metainfo");
    for dir in [&applications, &icons, &metainfo_dir] {
        fs::create_dir_all(dir)?;
    }
    fs::copy(&desktop, applications.join(format!("{ID}.desktop")))?;
    fs::copy(&icon, icons.join(format!("{ID}.svg")))?;
    fs::copy(&metainfo, metainfo_dir.join(format!("{ID}.metainfo.xml")))?;

    let output = root.join(format!("FFPWA_Manager-{version}-bare-x86_64.AppImage"));
    let mut tool = Command::new(tools.join("appimagetool-x86_64.AppImage"));
    tool.current_dir(root)
        .env("ARCH", "x86_64")
        .arg(&appdir)
        .arg(&output);
    run_command(&mut tool, "appimagetool")?;

    Ok(())
}

/// Date of the last commit (YYYY-MM-DD), or today's date if git isn't available.
fn release_date() -> Result<String> {
    if let Ok(output) = Command::new("git").args(["log", "-1", "--format=%cs"]).output() {
        if output.status.success() {
            let date = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !date.is_empty() {
                return Ok(date);
            }
        }
    }

    let output = Command::new("date").arg("+%F").output()?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn read_package_version(manifest: &Path) -> Result<String> {
    let contents = fs::read_to_string(manifest)?;
    let mut in_package_section = false;

    for line in contents.lines() {
        let line = line.trim();

        if line.starts_with('[') && line.ends_with(']') {
            in_package_section = line == "[package]";
            continue;
        }

        if in_package_section {
            if let Some(value) = line.strip_prefix("version") {
                let Some(value) = value.trim_start().strip_prefix('=') else {
                    continue;
                };
                let value = value.trim();
                if let Some(version) = value
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'))
                {
                    return Ok(version.to_owned());
                }
            }
        }
    }

    Err("could not find [package].version in Cargo.toml".into())
}

fn check_requirements(commands: &[&str]) -> Result<()> {
    let missing: Vec<_> = commands
        .iter()
        .filter(|command| !command_exists(command))
        .copied()
        .collect();

    if !missing.is_empty() {
        return Err(format!("Missing commands: {}", missing.join(" ")).into());
    }

    Ok(())
}

fn command_exists(command: &str) -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };

    env::split_paths(&path).any(|directory| {
        let candidate = directory.join(command);
        candidate.is_file()
    })
}

fn fetch(tools: &Path, url: &str, filename: &str) -> Result<()> {
    let destination = tools.join(filename);

    if is_executable(&destination) {
        return Ok(());
    }

    println!("Downloading {filename}");
    fs::create_dir_all(tools)?;

    let partial = tools.join(format!("{filename}.part"));
    remove_file_if_exists(&partial)?;

    let status = Command::new("curl")
        .args(["-fL", "--retry", "3", "-o"])
        .arg(&partial)
        .arg(url)
        .status()?;

    if !status.success() {
        remove_file_if_exists(&partial)?;
        return Err(format!("download failed: {filename}").into());
    }

    set_executable(&partial)?;
    fs::rename(&partial, &destination)?;

    Ok(())
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
            .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }

    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

fn set_executable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(path)?.permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions)?;
    }

    Ok(())
}

fn prepend_path(directory: &Path) -> Result<std::ffi::OsString> {
    let current = env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![directory.to_path_buf()];
    paths.extend(env::split_paths(&current));
    Ok(env::join_paths(paths)?)
}

fn remove_file_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn remove_dir_if_exists(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn run_command(command: &mut Command, description: &str) -> Result<()> {
    let status = command
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()?;

    if !status.success() {
        return Err(format!("{description} failed with status {status}").into());
    }

    Ok(())
}
