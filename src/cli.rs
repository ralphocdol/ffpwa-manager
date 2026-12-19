//! Forwards firefoxpwa CLI commands when the AppImage is used as a launcher.
//!
//! Web app desktop entries can point back at this AppImage so a sandbox launcher
//! can start the AppImage as its target. Commands that start with a firefoxpwa
//! verb are executed on the real firefoxpwa binary instead of opening the GUI.

use std::ffi::OsString;
use std::io;
use std::process::Command;

const VERBS: [&str; 3] = ["site", "profile", "runtime"];

#[cfg(target_os = "linux")]
const PR_SET_CHILD_SUBREAPER: i32 = 36;

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn prctl(option: i32, ...) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
}

fn is_cli(args: &[OsString]) -> bool {
    args.first()
        .and_then(|arg| arg.to_str())
        .is_some_and(|arg| VERBS.contains(&arg))
}

fn site_launch_id(args: &[OsString]) -> Option<&str> {
    if args.first()?.to_str()? != "site" || args.get(1)?.to_str()? != "launch" {
        return None;
    }
    args.get(2)?.to_str()
}

/// Runs firefoxpwa when the AppImage was started with a CLI command.
///
/// Returns only for GUI launches. A forwarded command stays alive for as long as
/// the web app runs, so an enclosing sandbox is not torn down early.
pub fn run() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if !is_cli(&args) {
        return;
    }

    if let Some(ulid) = site_launch_id(&args)
        && let Err(error) = crate::launcher::apply_sandbox_identity(Some(ulid))
    {
        eprintln!("could not set up the web app window identity: {error}");
    }

    let settings = crate::settings::get();
    let mut command = if settings.uses_managed() {
        Command::new(settings.managed_firefoxpwa())
    } else {
        Command::new("firefoxpwa")
    };

    if settings.uses_managed() {
        command.env("FFPWA_SYSDATA", settings.sys_dir());
        command.env("FFPWA_USERDATA", settings.data_dir());
    } else {
        if let Some(dir) = settings.sys_dir_override() {
            command.env("FFPWA_SYSDATA", dir);
        }
        if let Some(dir) = settings.data_dir_override() {
            command.env("FFPWA_USERDATA", dir);
        }
    }

    crate::connector::clean_appimage_env(&mut command);
    command.args(&args);

    let program = command.get_program().to_string_lossy().into_owned();

    // firefoxpwa starts the browser and exits immediately on Linux. This process
    // has to outlive it, or an enclosing sandbox may be torn down while the
    // browser is still starting. Become a subreaper so the orphaned browser is reparented to
    // us, then wait for it to finish.
    #[cfg(target_os = "linux")]
    unsafe {
        prctl(PR_SET_CHILD_SUBREAPER, 1usize, 0usize, 0usize, 0usize);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            eprintln!("failed to start {program}: {error}");
            std::process::exit(127);
        }
    };

    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("failed to wait for {program}: {error}");
            std::process::exit(127);
        }
    };

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }

    wait_for_children();
    std::process::exit(0);
}

/// Waits for children reparented to this process after firefoxpwa exits.
fn wait_for_children() {
    #[cfg(target_os = "linux")]
    {
        const EINTR: i32 = 4;
        const ECHILD: i32 = 10;

        loop {
            let mut status = 0;
            let pid = unsafe { waitpid(-1, &mut status, 0) };
            if pid > 0 {
                continue;
            }

            let error = io::Error::last_os_error();
            match error.raw_os_error() {
                Some(EINTR) => continue,
                Some(ECHILD) => return,
                _ => {
                    eprintln!("failed to wait for the web app: {error}");
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn detects_firefoxpwa_verbs() {
        assert!(is_cli(&args(&["site", "launch", "abc"])));
        assert!(is_cli(&args(&["profile", "list"])));
        assert!(is_cli(&args(&["runtime", "install"])));
    }

    #[test]
    fn finds_site_launch_ids() {
        assert_eq!(
            site_launch_id(&args(&["site", "launch", "abc", "--protocol", "%u"])),
            Some("abc")
        );
        assert_eq!(site_launch_id(&args(&["site", "list"])), None);
        assert_eq!(site_launch_id(&args(&["profile", "list"])), None);
    }

    #[test]
    fn leaves_other_arguments_to_the_gui() {
        assert!(!is_cli(&args(&[])));
        assert!(!is_cli(&args(&["--help"])));
        assert!(!is_cli(&args(&["launch"])));
        assert!(!is_cli(&args(&["SITE"])));
    }
}
