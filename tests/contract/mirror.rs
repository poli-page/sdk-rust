//! What the census and the docs check share: the files of the contract mirror
//! at the commit `api-contract.pin` names, and running a command.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output};

const RAW_MIRROR: &str = "https://raw.githubusercontent.com/poli-page/api-contract";

/// Downloads `files` of the pinned commit into `dir` (`curl`).
pub fn download(files: &[&str], dir: &Path) -> Result<(), String> {
    let sha = include_str!("../../api-contract.pin")
        .split_whitespace()
        .next()
        .ok_or("api-contract.pin is empty")?;
    for file in files {
        run(Command::new("curl")
            .args([
                "-fsSL",
                "--retry",
                "12",
                "--retry-delay",
                "5",
                "--retry-max-time",
                "90",
                "--create-dirs",
                "-o",
            ])
            .arg(dir.join(file))
            .arg(format!("{RAW_MIRROR}/{sha}/{file}")))?;
    }
    Ok(())
}

/// Runs the command `with` builds for `python3`, or for `python` where there is
/// no `python3` (Windows).
pub fn run_python(with: impl Fn(&str) -> Command) -> Result<(), String> {
    let has_python3 = output_of(Command::new("python3").arg("--version"))
        .is_ok_and(|output| output.status.success());
    run(&mut with(if has_python3 { "python3" } else { "python" }))
}

pub fn run(command: &mut Command) -> Result<(), String> {
    let output = output_of(command)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(describe(command, &output))
    }
}

pub fn output_of(command: &mut Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|e| format!("cannot run {}: {e}", name(command)))
}

pub fn describe(command: &Command, output: &Output) -> String {
    format!(
        "{} failed ({}):\n{}{}",
        name(command),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn name(command: &Command) -> String {
    std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(OsStr::to_string_lossy)
        .collect::<Vec<_>>()
        .join(" ")
}
