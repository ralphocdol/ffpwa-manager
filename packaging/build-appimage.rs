use std::{
    env,
    error::Error,
    fs,
    path::Path,
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const ID: &str = "io.github.ralphocdol.ffpwamanager";
const BIN: &str = "ffpwa-manager";

const GH_USER: &str = "ralphocdol";
const GH_REPO: &str = "ffpwa-manager";
const UPDATE_CHANNEL: &str = "latest-all";

const LINUXDEPLOY_URL: &str = "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage";
const GTK_PLUGIN_URL: &str = "https://raw.githubusercontent.com/ralphocdol/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh";
const APPIMAGETOOL_URL: &str = "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage";

const LINUXDEPLOY_SHA256_ENV: &str = "FFPWA_LINUXDEPLOY_SHA256";
const GTK_PLUGIN_SHA256_ENV: &str = "FFPWA_GTK_PLUGIN_SHA256";
const APPIMAGETOOL_SHA256_ENV: &str = "FFPWA_APPIMAGETOOL_SHA256";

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

    check_requirements(&["cargo", "curl", "sha256sum"])?;
    if want_standard {
        check_requirements(&["patchelf", "glib-compile-schemas"])?;
    }

    let tools = root.join("tools");

    if update_tools {
        remove_file_if_exists(&tools.join("linuxdeploy-x86_64.AppImage"))?;
        remove_file_if_exists(&tools.join("linuxdeploy-plugin-gtk.sh"))?;
        remove_file_if_exists(&tools.join("appimagetool-x86_64.AppImage"))?;
    }

    let linuxdeploy_url =
        env::var("FFPWA_LINUXDEPLOY_URL").unwrap_or_else(|_| LINUXDEPLOY_URL.to_owned());
    let gtk_plugin_url =
        env::var("FFPWA_GTK_PLUGIN_URL").unwrap_or_else(|_| GTK_PLUGIN_URL.to_owned());
    let appimagetool_url =
        env::var("FFPWA_APPIMAGETOOL_URL").unwrap_or_else(|_| APPIMAGETOOL_URL.to_owned());

    if want_standard {
        fetch(
            &tools,
            &linuxdeploy_url,
            "linuxdeploy-x86_64.AppImage",
            LINUXDEPLOY_SHA256_ENV,
        )?;
        fetch(
            &tools,
            &gtk_plugin_url,
            "linuxdeploy-plugin-gtk.sh",
            GTK_PLUGIN_SHA256_ENV,
        )?;
    }
    if want_bare {
        fetch(
            &tools,
            &appimagetool_url,
            "appimagetool-x86_64.AppImage",
            APPIMAGETOOL_SHA256_ENV,
        )?;
    }

    if update_tools {
        println!("Update tools completed.");
    } else {
        let version = read_package_version(&root.join("Cargo.toml"))?;
        let date = release_date()?;

        let build = root.join("build");
        fs::create_dir_all(&build)?;
        let dist = root.join("dist");
        fs::create_dir_all(&dist)?;
        clear_dist_artifacts(&dist, &version)?;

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

        validate_metadata(&build)?;

        run_command(
            Command::new("cargo").args(["build", "--release"]),
            "cargo build --release",
        )?;

        if want_standard {
            build_standard(&root, &build, &dist, &tools, &version)?;
        }
        if want_bare {
            build_bare(&root, &build, &dist, &tools, &version)?;
        }
        println!("AppImage packaging completed.");
    }
    Ok(())
}

fn update_information(variant: &str) -> String {
    format!(
        "gh-releases-zsync|{GH_USER}|{GH_REPO}|{UPDATE_CHANNEL}|FFPWA_Manager-*-{variant}-x86_64.AppImage.zsync"
    )
}

/// Bundles GTK4, libadwaita and everything they need.
fn build_standard(
    root: &Path,
    build: &Path,
    dist: &Path,
    tools: &Path,
    version: &str,
) -> Result<()> {
    let appdir = build.join("AppDir");
    remove_dir_if_exists(&appdir)?;

    let linuxdeploy = tools.join("linuxdeploy-x86_64.AppImage");
    let executable_path = root.join("target/release").join(BIN);
    let desktop_file = build.join(format!("{ID}.desktop"));
    let icon_file = root.join("packaging").join(format!("{ID}.svg"));
    let path = prepend_path(tools)?;
    let package_name = format!("FFPWA_Manager-{version}-standard-x86_64.AppImage");

    let mut deploy = Command::new(&linuxdeploy);
    deploy
        .current_dir(root)
        .env("PATH", &path)
        .env("NO_STRIP", "1")
        .arg("--appdir")
        .arg(&appdir)
        .arg("--executable")
        .arg(&executable_path)
        .arg("--desktop-file")
        .arg(&desktop_file)
        .arg("--icon-file")
        .arg(&icon_file)
        .args(["--plugin", "gtk"]);
    run_command(&mut deploy, "linuxdeploy GTK plugin")?;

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

    let dir_icon = appdir.join(".DirIcon");
    if !dir_icon.exists() {
        let icon_name = format!("{ID}.svg");
        if appdir.join(&icon_name).exists() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&icon_name, &dir_icon)?;
            #[cfg(not(unix))]
            fs::copy(appdir.join(&icon_name), &dir_icon)?;
        }
    }

    let output_path = dist.join(&package_name);
    let mut output = Command::new(&linuxdeploy);
    output
        .current_dir(dist)
        .env("PATH", &path)
        .env("NO_STRIP", "1")
        .env("LINUXDEPLOY_OUTPUT_VERSION", version)
        .env("LDAI_OUTPUT", &output_path)
        .env("LDAI_UPDATE_INFORMATION", update_information("standard"))
        .arg("--appdir")
        .arg(&appdir)
        .args(["--output", "appimage"]);
    run_command(&mut output, "linuxdeploy AppImage output")?;
    write_checksum(&output_path)?;

    Ok(())
}

/// Just the binary: GTK4 and libadwaita come from the system.
fn build_bare(root: &Path, build: &Path, dist: &Path, tools: &Path, version: &str) -> Result<()> {
    let package_name = format!("FFPWA_Manager-{version}-bare-x86_64.AppImage");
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
    // .DirIcon is what AppImage thumbnailers (e.g. GNOME AppImage Thumbnailer) look for.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(format!("{ID}.svg"), appdir.join(".DirIcon"))?;
    }
    #[cfg(not(unix))]
    {
        fs::copy(&icon, appdir.join(".DirIcon"))?;
    }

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

    let output = dist.join(&package_name);
    let mut tool = Command::new(tools.join("appimagetool-x86_64.AppImage"));
    tool.current_dir(dist)
        .env("ARCH", "x86_64")
        .arg("-u")
        .arg(update_information("bare"))
        .arg(&appdir)
        .arg(&output);
    run_command(&mut tool, "appimagetool")?;
    write_checksum(&output)?;

    Ok(())
}

fn validate_metadata(build: &Path) -> Result<()> {
    let desktop = build.join(format!("{ID}.desktop"));
    let metainfo = build.join(format!("{ID}.metainfo.xml"));

    if command_exists("desktop-file-validate") {
        let mut command = Command::new("desktop-file-validate");
        command.arg(&desktop);
        run_command(&mut command, "desktop-file-validate")?;
    } else {
        println!("warning: desktop-file-validate not found, skipping desktop entry validation");
    }

    if command_exists("appstreamcli") {
        let mut command = Command::new("appstreamcli");
        command.args(["validate", "--no-net"]).arg(&metainfo);
        run_command(&mut command, "appstreamcli validate")?;
    } else {
        println!("warning: appstreamcli not found, skipping AppStream validation");
    }

    Ok(())
}

/// Date of the last commit (YYYY-MM-DD), or today's date if git isn't available.
fn release_date() -> Result<String> {
    if let Ok(output) = Command::new("git")
        .args(["log", "-1", "--format=%cs"])
        .output()
    {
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

    env::split_paths(&path).any(|directory| is_executable(&directory.join(command)))
}

fn fetch(tools: &Path, url: &str, filename: &str, sha256_env: &str) -> Result<()> {
    let destination = tools.join(filename);

    if is_executable(&destination) {
        if let Ok(expected) = env::var(sha256_env) {
            let expected = expected.trim();
            if !expected.is_empty() {
                let actual = sha256_file(&destination)?;
                if !actual.eq_ignore_ascii_case(expected) {
                    return Err(format!(
                        "checksum mismatch for cached {filename}: expected {expected}, got {actual}"
                    )
                    .into());
                }
                println!("Checksum verified for cached {filename}");
            }
        }
        return Ok(());
    }

    println!("Downloading {filename}");
    fs::create_dir_all(tools)?;

    let partial = tools.join(format!("{filename}.part"));
    remove_file_if_exists(&partial)?;

    let status = Command::new("curl")
        .args([
            "--fail",
            "--location",
            "--retry",
            "3",
            "--proto",
            "=https",
            "--tlsv1.2",
            "--output",
        ])
        .arg(&partial)
        .arg(url)
        .status()?;

    if !status.success() {
        remove_file_if_exists(&partial)?;
        return Err(format!("download failed: {filename}").into());
    }

    let actual = sha256_file(&partial)?;
    match env::var(sha256_env) {
        Ok(expected) if !expected.trim().is_empty() => {
            let expected = expected.trim();
            if !actual.eq_ignore_ascii_case(expected) {
                remove_file_if_exists(&partial)?;
                return Err(format!(
                    "checksum mismatch for {filename}: expected {expected}, got {actual}"
                )
                .into());
            }
            println!("Checksum verified for {filename}");
        }
        _ => {
            println!("{filename} sha256: {actual}");
            println!("  set {sha256_env} to pin this version");
        }
    }

    set_executable(&partial)?;
    fs::rename(&partial, &destination)?;

    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let output = Command::new("sha256sum").arg(path).output()?;

    if !output.status.success() {
        return Err(format!("sha256sum failed for {}", path.display()).into());
    }

    let output = String::from_utf8_lossy(&output.stdout);
    let Some(sum) = output.split_whitespace().next() else {
        return Err(format!("could not read sha256sum output for {}", path.display()).into());
    };

    Ok(sum.to_owned())
}

fn write_checksum(path: &Path) -> Result<()> {
    let Some(file_name) = path.file_name() else {
        return Err(format!("could not determine output filename for {}", path.display()).into());
    };

    let checksum = sha256_file(path)?;
    let checksum_path = path.with_file_name(format!("{}.sha256", file_name.to_string_lossy()));
    fs::write(
        &checksum_path,
        format!("{checksum}  {}\n", file_name.to_string_lossy()),
    )?;
    println!("Wrote {}", checksum_path.display());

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

fn clear_dist_artifacts(dist: &Path, version: &str) -> Result<()> {
    for entry in fs::read_dir(dist)? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let prefix = format!("FFPWA_Manager-{version}-");
        if !file_name.starts_with(&prefix) {
            continue;
        }
        if file_name.ends_with(".AppImage")
            || file_name.ends_with(".AppImage.sha256")
            || file_name.ends_with(".AppImage.zsync")
        {
            fs::remove_file(path)?;
        }
    }
    Ok(())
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
