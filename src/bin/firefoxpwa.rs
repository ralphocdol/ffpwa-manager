use std::env;
use std::os::unix::process::CommandExt;
use std::process::Command;

fn main() {
    let home = env::var("HOME").expect("HOME not set");
    let id = env::var("FLATPAK_ID").expect("FLATPAK_ID not set");
    let data = format!("{home}/.var/app/{id}/firefoxpwa");

    let err = Command::new(format!("{data}/bin/firefoxpwa"))
        .env("FFPWA_SYSDATA", format!("{data}/share/firefoxpwa"))
        .args(env::args_os().skip(1))
        .exec(); // replaces this process; only returns on failure

    eprintln!("failed to start firefoxpwa at {data}/bin/firefoxpwa: {err}");
    std::process::exit(127);
}
