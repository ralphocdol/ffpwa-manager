//! Installs the upstream FirefoxPWA native program from a user-selected RPM.
//!
//! The user downloads the official RPM and points this module at it. Everything is extracted
//! inside an app-owned managed directory (never system locations).

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::settings;

const RELEASES_API: &str =
    "https://api.github.com/repos/filips123/PWAsForFirefox/releases/latest";
const UPDATE_CHECK_TTL: Duration = Duration::from_secs(10 * 60);

/// Version of the native program that was installed.
pub struct Installed {
    pub version: String,
}

/// Installs `firefoxpwa` and `firefoxpwa-connector` from an RPM.
pub fn install_from_rpm(rpm_path: &Path) -> Result<Installed, String> {
    let package = rpm::Package::open(rpm_path)
        .map_err(|error| format!("Could not read the selected RPM: {error}"))?;

    let name = package.metadata.get_name().unwrap_or_default();
    if name != "firefoxpwa" {
        return Err(format!(
            "This is not the FirefoxPWA native package (found \"{name}\"). \
             Download the firefoxpwa RPM from the official releases page."
        ));
    }

    let arch = package.metadata.get_arch().unwrap_or_default();
    validate_arch(arch)?;

    package
        .verify_digests()
        .map_err(|error| format!("The RPM failed its integrity check: {error}"))?;

    let version = package
        .metadata
        .get_version()
        .unwrap_or("unknown")
        .to_string();

    let root = settings::managed_root();
    let bin_dir = root.join("bin");
    let share_dir = root.join("share");
    fs::create_dir_all(&bin_dir)
        .map_err(|error| format!("Could not create {}: {error}", bin_dir.display()))?;
    fs::create_dir_all(&share_dir)
        .map_err(|error| format!("Could not create {}: {error}", share_dir.display()))?;

    // `Package::extract` requires the destination not to exist. Use a fresh
    // staging directory next to the final location so the move is atomic.
    let staging = root.join(format!(".native-install-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);

    let result = extract_into(&package, &staging, &bin_dir, &share_dir);
    let _ = fs::remove_dir_all(&staging);
    result?;
    crate::launcher::sync_managed_launcher_env()?;
    Ok(Installed { version })
}

/// Fetches the latest upstream FirefoxPWA release version from GitHub.
pub fn latest_upstream_version() -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let mut response = agent
        .get(RELEASES_API)
        .header("User-Agent", "ffpwa-manager")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| error.to_string())?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| error.to_string())?;
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|error| error.to_string())?;
    value["tag_name"]
        .as_str()
        .map(|tag| tag.trim_start_matches('v').to_string())
        .filter(|version| !version.is_empty())
        .ok_or_else(|| "no release version in response".to_string())
}

/// Current Unix timestamp in seconds.
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Time left before another manual update check is allowed.
pub fn update_check_remaining(checked_at: Option<u64>) -> Duration {
    let Some(checked_at) = checked_at else {
        return Duration::ZERO;
    };
    let elapsed = unix_now().saturating_sub(checked_at);
    UPDATE_CHECK_TTL.saturating_sub(Duration::from_secs(elapsed))
}

/// Compares dotted release versions, ignoring a leading `v`.
pub fn is_newer_version(latest: &str, installed: &str) -> bool {
    fn parts(version: &str) -> Vec<u64> {
        version
            .trim()
            .trim_start_matches('v')
            .split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse().ok())
            .collect()
    }

    let latest = parts(latest);
    let installed = parts(installed);
    if latest.is_empty() || installed.is_empty() {
        return false;
    }

    for index in 0..latest.len().max(installed.len()) {
        let next = latest.get(index).copied().unwrap_or(0);
        let current = installed.get(index).copied().unwrap_or(0);
        if next != current {
            return next > current;
        }
    }
    false
}

fn extract_into(
    package: &rpm::Package,
    staging: &Path,
    bin_dir: &Path,
    share_dir: &Path,
) -> Result<(), String> {
    package
        .extract(staging)
        .map_err(|error| format!("Could not extract the RPM: {error}"))?;

    let source_firefoxpwa = staging.join("usr/bin/firefoxpwa");
    let source_connector = staging.join("usr/libexec/firefoxpwa-connector");
    let source_share = staging.join("usr/share/firefoxpwa");

    require_file(&source_firefoxpwa)?;
    require_file(&source_connector)?;
    if !source_share.is_dir() {
        return Err(format!(
            "The RPM does not contain the expected FirefoxPWA data at {}.",
            source_share.display()
        ));
    }

    let firefoxpwa = bin_dir.join("firefoxpwa");
    let connector = bin_dir.join("firefoxpwa-connector");
    replace_file(&source_firefoxpwa, &firefoxpwa)?;
    replace_file(&source_connector, &connector)?;
    replace_dir(&source_share, &share_dir.join("firefoxpwa"))?;

    for (source, destination) in [
        (
            staging.join("usr/share/doc/firefoxpwa"),
            share_dir.join("doc/firefoxpwa"),
        ),
        (
            staging.join("usr/share/licenses/firefoxpwa"),
            share_dir.join("licenses/firefoxpwa"),
        ),
    ] {
        if source.is_dir() {
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
            }
            replace_dir(&source, &destination)?;
        }
    }

    set_executable(&firefoxpwa)?;
    set_executable(&connector)?;
    Ok(())
}

fn require_file(path: &Path) -> Result<(), String> {
    if path.is_file() {
        Ok(())
    } else {
        Err(format!(
            "The RPM does not contain the expected file {}.",
            path.display()
        ))
    }
}

fn replace_file(source: &Path, destination: &Path) -> Result<(), String> {
    if fs::symlink_metadata(destination).is_ok() {
        fs::remove_file(destination)
            .map_err(|error| format!("Could not replace {}: {error}", destination.display()))?;
    }
    fs::rename(source, destination)
        .map_err(|error| format!("Could not install {}: {error}", destination.display()))
}

fn replace_dir(source: &Path, destination: &Path) -> Result<(), String> {
    if fs::symlink_metadata(destination).is_ok() {
        fs::remove_dir_all(destination)
            .map_err(|error| format!("Could not replace {}: {error}", destination.display()))?;
    }
    fs::rename(source, destination)
        .map_err(|error| format!("Could not install {}: {error}", destination.display()))
}

fn set_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)
        .map_err(|error| format!("Could not mark {} as executable: {error}", path.display()))
}

fn validate_arch(arch: &str) -> Result<(), String> {
    let expected = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        "x86" => "i686",
        "arm" => "armv7hl",
        // Unknown architecture: let the package decide.
        _ => return Ok(()),
    };
    if arch == expected {
        Ok(())
    } else {
        Err(format!(
            "This RPM is built for {arch}, but this system needs the {expected} RPM."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_native_program_from_rpm() {
        let root =
            std::env::temp_dir().join(format!("ffpwa-rpm-extract-test-{}", std::process::id()));
        let bin_dir = root.clone();
        let share_dir = root.join("share");
        let staging = root.join(".staging");

        let mut builder = rpm::PackageBuilder::new(
            "firefoxpwa",
            "2.21.0",
            "MPL-2.0",
            "x86_64",
            "The native part of the PWAsForFirefox project",
        );
        builder
            .with_file_contents(
                "firefoxpwa binary".to_string().into_bytes(),
                rpm::FileOptions::new("/usr/bin/firefoxpwa").permissions(0o755),
            )
            .unwrap();
        builder
            .with_file_contents(
                "firefoxpwa-connector".to_string().into_bytes(),
                rpm::FileOptions::new("/usr/libexec/firefoxpwa-connector").permissions(0o755),
            )
            .unwrap();
        builder
            .with_file_contents(
                "userchrome".to_string().into_bytes(),
                rpm::FileOptions::new(
                    "/usr/share/firefoxpwa/userchrome/pwa/utils/systemIntegration.sys.mjs",
                )
                .permissions(0o644),
            )
            .unwrap();
        builder
            .with_file_contents(
                "firefoxpwa copyright".to_string().into_bytes(),
                rpm::FileOptions::new("/usr/share/licenses/firefoxpwa/copyright")
                    .permissions(0o644),
            )
            .unwrap();
        let package = builder.build().unwrap();

        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(&share_dir).unwrap();
        let result = extract_into(&package, &staging, &bin_dir, &share_dir);

        assert!(result.is_ok(), "extract failed: {:?}", result.err());
        assert!(bin_dir.join("firefoxpwa").is_file());
        assert!(bin_dir.join("firefoxpwa-connector").is_file());
        assert!(
            bin_dir
                .join("share/firefoxpwa/userchrome/pwa/utils/systemIntegration.sys.mjs")
                .is_file()
        );
        assert!(
            bin_dir
                .join("share/licenses/firefoxpwa/copyright")
                .is_file()
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn validates_arch_for_this_platform() {
        let expected = match std::env::consts::ARCH {
            "x86_64" => Some("x86_64"),
            "aarch64" => Some("aarch64"),
            "x86" => Some("i686"),
            "arm" => Some("armv7hl"),
            _ => None,
        };

        match expected {
            Some(expected) => {
                assert!(validate_arch(expected).is_ok());
                assert!(validate_arch("definitely-wrong").is_err());
            }
            None => assert!(validate_arch("anything").is_ok()),
        }
    }
}
