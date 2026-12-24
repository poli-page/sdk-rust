//! `scripts/check-contract-version.sh` refuses a release that removes a public
//! symbol without a major bump. Each case runs a copy of the script in a small
//! crate of its own, against local repositories that stand for the SDK's
//! releases and for the API contract. It needs git, cargo and Python 3.

// The release scripts run on Linux and macOS only.
#![cfg(unix)]

mod support;

use std::fs;
use std::path::Path;

use tempfile::TempDir;

const LIB: &str = r#"pub mod render;

pub use render::Render;

pub const LIMIT: u32 = 1;
pub fn render_to_file() {}
pub enum Code {
    Gone,
    NotFound,
}
impl From<bool> for Code { fn from(_: bool) -> Self { Self::Gone } }
impl From<u32> for Code { fn from(_: u32) -> Self { Self::Gone } }
pub struct Options {
    pub retries: u32,
    secret: u32,
}
fn internal() {}
#[cfg(feature = "blocking")]
pub fn block_on() {}
"#;

const RENDER: &str = "pub struct Render;
impl Render {
    pub fn pdf(&self) {}
    pub fn preview(&self) {}
    pub(crate) fn helper(&self) {}
}
";

/// A file of the crate, the text to replace in it, and what replaces it.
type Edit = (&'static str, &'static str, &'static str);

const WITHOUT_FUNCTION: Edit = ("src/lib.rs", "pub fn render_to_file() {}\n", "");

/// Writes the crate, as the last release has it but for `edits`.
fn write_crate(dir: &Path, version: &str, edits: &[Edit]) {
    let manifest = format!(
        "[package]\nname = \"poli-page\"\nversion = \"{version}\"\nedition = \"2021\"\n\n\
         [features]\nblocking = []\n\n[workspace]\n"
    );
    let lock =
        format!("version = 4\n\n[[package]]\nname = \"poli-page\"\nversion = \"{version}\"\n");
    fs::create_dir_all(dir.join("src")).unwrap();
    for (file, source) in [
        ("Cargo.toml", manifest.as_str()),
        ("Cargo.lock", &lock),
        ("src/lib.rs", LIB),
        ("src/render.rs", RENDER),
    ] {
        fs::write(dir.join(file), source).unwrap();
    }
    for (file, from, to) in edits {
        let source = fs::read_to_string(dir.join(file)).unwrap();
        assert!(source.contains(from), "{file} has no `{from}`");
        fs::write(dir.join(file), source.replace(from, to)).unwrap();
    }
}

struct Run {
    passed: bool,
    output: String,
}

impl Run {
    /// The symbols the script lists as removed.
    fn removed(&self) -> Vec<&str> {
        self.output
            .split_once("takes a major bump:\n")
            .map_or_else(Vec::new, |(_, list)| list.lines().map(str::trim).collect())
    }
}

/// The repositories of the SDK's releases and of the API contract.
struct Sandbox {
    dir: TempDir,
    pin: String,
}

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let releases = dir.path().join("releases");
        // Every tag but v0.19.0, the last release before 0.29.0, has a symbol
        // no case has: comparing with one of them fails.
        write_crate(
            &releases,
            "0.19.0",
            &[("src/lib.rs", "fn internal", "pub fn old() {}\nfn internal")],
        );
        support::commit(&releases);
        for tag in ["v0.9.0", "v0.18.0", "v0.19.1-rc.1", "v0.30.0"] {
            support::git(&releases, &["tag", tag]);
        }
        write_crate(&releases, "0.19.0", &[]);
        support::commit(&releases);
        support::git(&releases, &["tag", "-a", "-m", "v0.19.0", "v0.19.0"]);

        let contract = dir.path().join("contract");
        fs::create_dir(&contract).unwrap();
        let sha = support::commit(&contract);
        for tag in ["v0.19.0", "v0.29.0", "v1.0.0"] {
            support::git(&contract, &["tag", tag]);
        }
        Self {
            dir,
            pin: format!("{sha} v0.19.0\n"),
        }
    }

    /// Runs the script, with `args`, on the crate at `version` with `edits`.
    fn check(&self, version: &str, edits: &[Edit], args: &[&str]) -> Run {
        self.check_against("releases", version, edits, args)
    }

    fn check_against(&self, releases: &str, version: &str, edits: &[Edit], args: &[&str]) -> Run {
        let sdk = tempfile::tempdir_in(self.dir.path()).unwrap();
        write_crate(sdk.path(), version, edits);
        fs::write(sdk.path().join("api-contract.pin"), &self.pin).unwrap();
        let script = "scripts/check-contract-version.sh";
        fs::create_dir(sdk.path().join("scripts")).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(script),
            sdk.path().join(script),
        )
        .unwrap();

        let output = support::command("bash", sdk.path())
            .arg(script)
            .args(args)
            .env("SDK_REMOTE", support::url(&self.dir.path().join(releases)))
            .env(
                "API_CONTRACT_REMOTE",
                support::url(&self.dir.path().join("contract")),
            )
            // As in the Release workflow.
            .env("RUSTFLAGS", "-D warnings")
            .env("RUSTDOCFLAGS", "-D warnings")
            .output()
            .expect("cannot run bash");
        Run {
            passed: output.status.success(),
            output: format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ),
        }
    }
}

#[test]
fn passes_when_no_public_symbol_is_removed() {
    let cases: [(&str, &[Edit]); 5] = [
        ("nothing changed", &[]),
        (
            "a new function",
            &[(
                "src/lib.rs",
                "fn internal",
                "pub fn added() {}\nfn internal",
            )],
        ),
        (
            "private items removed",
            &[
                ("src/lib.rs", "    secret: u32,\n", ""),
                ("src/lib.rs", "fn internal() {}\n", ""),
                ("src/render.rs", "    pub(crate) fn helper(&self) {}\n", ""),
            ],
        ),
        (
            "an item moved, re-exported at its path",
            &[(
                "src/lib.rs",
                "pub const LIMIT: u32 = 1;",
                "mod limits { pub const LIMIT: u32 = 1; }\npub use limits::LIMIT;",
            )],
        ),
        (
            "an item moved, re-exported by a glob",
            &[(
                "src/lib.rs",
                "pub const LIMIT: u32 = 1;",
                "mod limits { pub const LIMIT: u32 = 1; }\npub use limits::*;",
            )],
        ),
    ];
    let sandbox = Sandbox::new();
    for (what, edits) in cases {
        let run = sandbox.check("0.29.0", edits, &[]);
        assert!(run.passed, "{what}: {}", run.output);
        assert!(
            run.output
                .contains("no public symbol removed since v0.19.0"),
            "{what}: {}",
            run.output
        );
    }
}

#[test]
fn fails_on_a_removal_without_a_major_bump() {
    // What, the edit, and the start of each line the script then lists.
    let cases: [(&str, Edit, &[&str]); 7] = [
        (
            "a function",
            WITHOUT_FUNCTION,
            &["poli_page::render_to_file"],
        ),
        (
            "a method",
            ("src/render.rs", "    pub fn preview(&self) {}\n", ""),
            &[
                "poli_page::Render::preview",
                "poli_page::render::Render::preview",
            ],
        ),
        (
            "a public field",
            ("src/lib.rs", "pub retries", "retries"),
            &["poli_page::Options::retries"],
        ),
        (
            "an enum variant",
            ("src/lib.rs", "    NotFound,\n", ""),
            &["poli_page::Code::NotFound"],
        ),
        (
            "a re-export",
            ("src/lib.rs", "pub use render::Render;\n", ""),
            &[
                "poli_page::Render",
                "poli_page::Render::pdf",
                "poli_page::Render::preview",
            ],
        ),
        (
            "one of two impls of a trait",
            (
                "src/lib.rs",
                "impl From<bool> for Code { fn from(_: bool) -> Self { Self::Gone } }\n",
                "",
            ),
            &["poli_page::Code: impl From"],
        ),
        (
            "an item behind a feature",
            (
                "src/lib.rs",
                "#[cfg(feature = \"blocking\")]\npub fn block_on() {}\n",
                "",
            ),
            &["poli_page::block_on"],
        ),
    ];
    let sandbox = Sandbox::new();
    for (what, edit, expected) in cases {
        let run = sandbox.check("0.29.0", &[edit], &[]);
        assert!(!run.passed, "{what}: {}", run.output);
        let removed = run.removed();
        assert!(
            removed.len() == expected.len()
                && removed
                    .iter()
                    .zip(expected)
                    .all(|(line, start)| line.starts_with(start)),
            "{what}: expected {expected:#?}: {}",
            run.output
        );
    }
}

#[test]
fn a_new_major_may_remove_a_public_symbol() {
    let run = Sandbox::new().check("1.0.0", &[WITHOUT_FUNCTION], &[]);
    assert!(run.passed, "{}", run.output);
    assert!(run.output.contains("new major"), "{}", run.output);
}

#[test]
fn a_release_version_given_wins_over_cargo_toml_and_checks_the_contract() {
    let sandbox = Sandbox::new();
    for (release, cargo_toml, passes) in [("0.19.1", "1.0.0", false), ("v1.0.0", "0.29.0", true)] {
        let run = sandbox.check(cargo_toml, &[WITHOUT_FUNCTION], &[release]);
        assert_eq!(run.passed, passes, "{release}: {}", run.output);
        assert!(
            run.output.contains("matches release"),
            "{release}: {}",
            run.output
        );
    }
}

#[test]
fn passes_before_the_first_release() {
    let run = Sandbox::new().check("0.9.0", &[WITHOUT_FUNCTION], &[]);
    assert!(run.passed, "{}", run.output);
    assert!(
        run.output.contains("no release before v0.9.0"),
        "{}",
        run.output
    );
}

#[test]
fn fails_when_the_releases_cannot_be_listed() {
    let run = Sandbox::new().check_against("absent", "0.29.0", &[], &[]);
    assert!(!run.passed, "{}", run.output);
    assert!(
        run.output.contains("cannot list the tags of"),
        "{}",
        run.output
    );
}
