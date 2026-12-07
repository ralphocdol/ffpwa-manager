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

const FLATPAK_RUNTIME: &str = "org.gnome.Platform/x86_64/51";
const FLATPAK_SDK: &str = "org.gnome.Sdk/x86_64/51";
const FLATPAK_BRANCH: &str = "latest";

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    check_requirements(&["cargo", "flatpak"])?;

    let runtime = env::var("FFPWA_FLATPAK_RUNTIME").unwrap_or_else(|_| FLATPAK_RUNTIME.to_owned());
    let sdk = env::var("FFPWA_FLATPAK_SDK").unwrap_or_else(|_| FLATPAK_SDK.to_owned());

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

    let version = read_package_version(&root.join("Cargo.toml"))?;
    let date = release_date()?;

    let build = root.join("build");
    fs::create_dir_all(&build)?;
    let dist = root.join("dist");
    fs::create_dir_all(&dist)?;
    clear_dist_artifacts(&dist)?;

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

    build_flatpak(&root, &build, &dist, &version, &runtime, &sdk)?;

    println!("Flatpak packaging completed.");
    Ok(())
}

/// Produces a minimal single-file Flatpak bundle. The GNOME runtime carries
/// GTK4, libadwaita and everything else the app needs, so the bundle only ships
/// the binary plus desktop metadata -- no modules, no extra downloads.
fn build_flatpak(
    root: &Path,
    build: &Path,
    dist: &Path,
    version: &str,
    runtime: &str,
    sdk: &str,
) -> Result<()> {
    let package_name = format!("FFPWA_Manager-{version}-bare.flatpak");
    let build_dir = build.join("flatpak");
    let repo_dir = build.join("flatpak-repo");
    let output_path = dist.join(&package_name);

    remove_dir_if_exists(&build_dir)?;
    remove_dir_if_exists(&repo_dir)?;

    let mut init = Command::new("flatpak");
    init.arg("build-init")
        .arg(&build_dir)
        .arg(ID)
        .arg(sdk)
        .arg(runtime)
        .arg(FLATPAK_BRANCH);
    run_command(&mut init, "flatpak build-init")?;

    let app_files = build_dir.join("files");
    let binary = app_files.join("bin").join(BIN);
    fs::create_dir_all(app_files.join("bin"))?;
    fs::copy(root.join("target/release").join(BIN), &binary)?;
    set_executable(&binary)?;

    fs::create_dir_all(app_files.join("share/applications"))?;
    fs::copy(
        build.join(format!("{ID}.desktop")),
        app_files.join("share/applications").join(format!("{ID}.desktop")),
    )?;

    let icons = app_files.join("share/icons/hicolor/scalable/apps");
    fs::create_dir_all(&icons)?;
    fs::copy(
        root.join("packaging").join(format!("{ID}.svg")),
        icons.join(format!("{ID}.svg")),
    )?;

    let metainfo_dir = app_files.join("share/metainfo");
    fs::create_dir_all(&metainfo_dir)?;
    fs::copy(
        build.join(format!("{ID}.metainfo.xml")),
        metainfo_dir.join(format!("{ID}.metainfo.xml")),
    )?;

    let mut finish = Command::new("flatpak");
    finish
        .arg("build-finish")
        .arg(&build_dir)
        .arg(format!("--command={BIN}"))
        .arg("--socket=wayland")
        .arg("--socket=fallback-x11")
        .arg("--device=dri")
        .arg("--share=network")
        .arg("--env=FFPWA_EXECUTABLES=/app/bin");
    run_command(&mut finish, "flatpak build-finish")?;

    let mut export = Command::new("flatpak");
    export
        .arg("build-export")
        .arg(&repo_dir)
        .arg(&build_dir)
        .arg(FLATPAK_BRANCH);
    run_command(&mut export, "flatpak build-export")?;

    let mut update_repo = Command::new("flatpak");
    update_repo.arg("build-update-repo").arg(&repo_dir);
    run_command(&mut update_repo, "flatpak build-update-repo")?;

    let mut bundle = Command::new("flatpak");
    bundle
        .current_dir(dist)
        .arg("build-bundle")
        .arg(&repo_dir)
        .arg(&package_name)
        .arg(ID)
        .arg(FLATPAK_BRANCH);
    run_command(&mut bundle, "flatpak build-bundle")?;

    write_checksum(&output_path)?;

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

fn remove_dir_if_exists(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn clear_dist_artifacts(dist: &Path) -> Result<()> {
    for entry in fs::read_dir(dist)? {
        let path = entry?.path();
        if !path.is_file() {
            continue;
        }
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("AppImage" | "flatpak" | "sha256" | "zsync") => fs::remove_file(path)?,
            _ => {}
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
