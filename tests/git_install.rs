//! Integrations depend on a commit of `main`, not on a release:
//! `poli-page = { git = "…", rev = "<commit>", version = "X.Y" }` (the exact
//! version for a prerelease). This commits
//! the SDK's tracked files and resolves that dependency in an empty crate: it
//! needs git, cargo and the network.

mod support;

use std::fs;
use std::path::Path;

/// Copies the files git tracks in `from` into `to`.
fn copy_tracked(from: &Path, to: &Path) {
    for file in support::git(from, &["ls-files", "-z"]).split_terminator('\0') {
        let target = to.join(file);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(from.join(file), target).unwrap();
    }
}

/// The `X.Y` of the API contract `api-contract.pin` names, which the next
/// release shares.
fn contract_minor() -> String {
    let tag = include_str!("../api-contract.pin")
        .split_whitespace()
        .nth(1)
        .expect("api-contract.pin: '<commit> vX.Y.Z'");
    let mut numbers = tag.trim_start_matches('v').split('.');
    format!("{}.{}", numbers.next().unwrap(), numbers.next().unwrap())
}

#[test]
fn a_commit_installs_with_the_next_release_version() {
    let tmp = tempfile::tempdir().unwrap();
    let (sdk, consumer) = (tmp.path().join("sdk"), tmp.path().join("consumer"));
    copy_tracked(Path::new(env!("CARGO_MANIFEST_DIR")), &sdk);
    let rev = support::commit(&sdk);

    let (package, minor) = (env!("CARGO_PKG_VERSION"), contract_minor());
    assert!(
        package.starts_with(&format!("{minor}.")),
        "Cargo.toml is {package}, the pinned contract {minor}"
    );
    // Cargo never picks a prerelease for `X.Y`: one installs under its exact version.
    let requirement = if env!("CARGO_PKG_VERSION_PRE").is_empty() {
        minor
    } else {
        format!("={package}")
    };
    let manifest = format!(
        "[package]\nname = \"consumer\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [dependencies]\npoli-page = {{ git = \"{}\", rev = \"{rev}\", version = \"{requirement}\" }}\n\n\
         [workspace]\n",
        support::url(&sdk),
    );
    fs::create_dir_all(consumer.join("src")).unwrap();
    fs::write(consumer.join("Cargo.toml"), manifest).unwrap();
    fs::write(consumer.join("src/lib.rs"), "").unwrap();

    let output = support::command(env!("CARGO"), &consumer)
        .args(["metadata", "--format-version", "1"])
        .output()
        .expect("cannot run cargo");
    assert!(
        output.status.success(),
        "a commit of main does not install as poli-page {requirement}:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let installed = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|package| package["name"] == "poli-page")
        .expect("poli-page is not in the consumer's graph");
    assert_eq!(installed["version"], package);
}
