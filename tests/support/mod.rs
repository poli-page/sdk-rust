//! What the tests of the release check and of the commit install share: commands
//! run with none of the settings of the `cargo test` that runs them, and git.

use std::path::Path;
use std::process::Command;

/// `program`, run in `dir`, without the `GIT_*` a git hook sets (they would
/// point git at this repository) and without the build settings cargo and
/// cargo-llvm-cov pass down.
pub fn command(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(dir);
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        let dropped = ["GIT_", "CARGO_", "RUSTC", "RUSTFLAGS", "RUSTDOC"]
            .iter()
            .any(|prefix| text.starts_with(prefix));
        if dropped && text != "CARGO_HOME" {
            command.env_remove(&name);
        }
    }
    command
}

/// Runs git in `dir` and returns what it prints.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let output = command("git", dir)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .output()
        .expect("cannot run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Commits everything in `dir`, a repository from then on: the commit.
pub fn commit(dir: &Path) -> String {
    git(dir, &["init", "-q"]);
    // `-f`: a tracked file may match an ignore rule.
    git(dir, &["add", "-A", "-f"]);
    git(dir, &["commit", "-q", "--allow-empty", "-m", "commit"]);
    git(dir, &["rev-parse", "HEAD"])
}

/// The `file://` URL of the repository in `dir`.
pub fn url(dir: &Path) -> String {
    url::Url::from_directory_path(dir)
        .expect("an absolute path")
        .to_string()
}
