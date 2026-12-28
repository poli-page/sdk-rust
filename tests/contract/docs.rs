//! Docs coverage: the reference pages generated from the census
//! (`scripts/extract-api/`), then the mirror's `check-consumer.py docs` on them.
//!
//! Needs `npm`, `rustup` (the extractor installs its pinned nightly), Python
//! 3.9+, `curl`, git and the network.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::mirror;

/// What this test run compiles with (`cargo llvm-cov` and CI set them), which
/// the extractor's nightly rustdoc must not inherit.
const COMPILER_ENV: [&str; 7] = [
    "RUSTC",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    "RUSTDOC",
    "RUSTFLAGS",
    "RUSTDOCFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
];

/// Generates the reference from `contract`, then checks its coverage.
pub fn check(contract: &str) -> Result<(), String> {
    let contract = std::path::absolute(contract).map_err(|e| format!("{contract}: {e}"))?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    generate(root, &contract)?;
    lists_every_argument_of_render_to_file(root)?;
    quotes_every_method_description(root)?;
    lists_the_codes_the_method_can_return(root)?;

    let tmp = tempfile::tempdir().map_err(|e| format!("temporary directory: {e}"))?;
    mirror::download(&["check-consumer.py"], tmp.path())?;
    let history = full_history(root, tmp.path())?;
    mirror::run_python(|python| {
        let mut command = Command::new(python);
        command
            .args(["-X", "utf8"])
            .arg(tmp.path().join("check-consumer.py"))
            .arg("docs")
            .current_dir(root)
            .env("POLI_CONTRACT", &contract);
        if let Some(git_dir) = &history {
            command.env("GIT_DIR", git_dir);
        }
        command
    })
}

/// `render_to_file` is no method of the census, so no param of the contract
/// stands for its arguments: the page takes them all from the signature.
fn lists_every_argument_of_render_to_file(root: &Path) -> Result<(), String> {
    let page = root.join("docs/src/content/docs/reference/methods/render-to-file.mdx");
    let text = std::fs::read_to_string(&page).map_err(|e| format!("{}: {e}", page.display()))?;
    for argument in ["client", "input", "path"] {
        if !text.contains(&format!(r#""name":"{argument}""#)) {
            return Err(format!("{}: no row for `{argument}`", page.display()));
        }
    }
    Ok(())
}

/// Method page, code, and whether the method can return it.
const METHOD_CODES: [(&str, &str, bool); 9] = [
    // The answer is HTML, never decoded as JSON.
    ("render-preview", "invalid_response", false),
    ("auth-whoami", "API_KEY_EXPIRED", true),
    ("auth-whoami", "ACCOUNT_DELETION_SCHEDULED", true),
    ("auth-whoami", "VALIDATION_ERROR", false),
    ("documents-verify-bytes", "ORGANIZATION_CANCELLED", true),
    ("render-to-file", "TEMPLATE_HTML_MISSING", true),
    ("render-preview", "UNSUPPORTED_FEATURE", true),
    ("documents-thumbnails", "UNSUPPORTED_FEATURE", true),
    ("documents-thumbnails", "OVERAGE_CAP_EXCEEDED", false),
];

fn lists_the_codes_the_method_can_return(root: &Path) -> Result<(), String> {
    for (method, code, listed) in METHOD_CODES {
        let page = root.join(format!(
            "docs/src/content/docs/reference/methods/{method}.mdx"
        ));
        let text =
            std::fs::read_to_string(&page).map_err(|e| format!("{}: {e}", page.display()))?;
        if text.contains(&format!(r#""code":"{code}""#)) != listed {
            return Err(format!(
                "{}: `{code}` should be listed: {listed}",
                page.display()
            ));
        }
    }
    Ok(())
}

/// A doc sentence may hold `: `, which an unquoted frontmatter value cannot, and
/// only the site build, which no pull request runs, would say so.
fn quotes_every_method_description(root: &Path) -> Result<(), String> {
    let methods = root.join("docs/src/content/docs/reference/methods");
    let pages = std::fs::read_dir(&methods).map_err(|e| format!("{}: {e}", methods.display()))?;
    for page in pages {
        let path = page.map_err(|e| e.to_string())?.path();
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let quoted = text
            .lines()
            .find_map(|line| line.strip_prefix("description: "))
            .is_some_and(|value| serde_json::from_str::<String>(value).is_ok());
        if !quoted {
            return Err(format!("{}: no quoted description", path.display()));
        }
    }
    Ok(())
}

/// Runs the extractor, with the `tsx` the docs site locks.
fn generate(root: &Path, contract: &Path) -> Result<(), String> {
    let lock: Value = serde_json::from_str(include_str!("../../docs/package-lock.json"))
        .map_err(|e| format!("docs/package-lock.json: {e}"))?;
    let tsx = lock["packages"]["node_modules/tsx"]["version"]
        .as_str()
        .ok_or("docs/package-lock.json locks no tsx")?;
    let mut command = Command::new(if cfg!(windows) { "npm.cmd" } else { "npm" });
    command
        .args(["exec", "--yes"])
        .arg(format!("--package=tsx@{tsx}"))
        .args(["--", "tsx", "scripts/extract-api/main.ts"])
        .current_dir(root)
        .env("POLI_CONTRACT", contract)
        // Its own target directory: the outer `cargo test` holds the other.
        .env(
            "CARGO_TARGET_DIR",
            Path::new(env!("CARGO_TARGET_TMPDIR")).join("reference"),
        );
    for name in COMPILER_ENV {
        command.env_remove(name);
    }
    mirror::run(&mut command)
}

/// What `git args` prints in `dir`. Run from a git hook, `GIT_DIR` names the
/// caller's repository, which would stand for the one at `dir`.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE");
    let output = mirror::output_of(&mut command)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
        Err(mirror::describe(&command, &output))
    }
}

/// The check reads the last release from git, which a shallow clone (CI's
/// checkout) does not know. For one, the git directory of a throwaway
/// repository under `tmp` holding HEAD, its history and the tags; `None` when
/// the clone has its history.
fn full_history(root: &Path, tmp: &Path) -> Result<Option<PathBuf>, String> {
    let ask = |args: &[&str]| git(root, args);
    if ask(&["rev-parse", "--is-shallow-repository"])? != "true" {
        return Ok(None);
    }
    let origin = ask(&["remote", "get-url", "origin"])?;
    let head = ask(&["rev-parse", "HEAD"])?;

    let repository = tmp.join("history");
    // Run from a git hook, GIT_DIR names the caller's repository, which `init`
    // would take over the directory it is given.
    mirror::run(
        Command::new("git")
            .args(["init", "--quiet"])
            .arg(&repository)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE"),
    )?;
    let git_dir = repository.join(".git");
    let in_history = |args: &[&str]| {
        mirror::run(
            Command::new("git")
                .arg("--git-dir")
                .arg(&git_dir)
                .args(args),
        )
    };
    let fetch = |refs: &str| {
        in_history(&[
            "fetch",
            "--quiet",
            &origin,
            refs,
            "+refs/tags/*:refs/tags/*",
        ])
    };
    if fetch(&head).is_err() {
        // A commit not pushed yet (the pre-push hook): origin's branches give
        // the history below it, the clone's objects the rest. Named only after
        // the fetch, which would take the clone's commits for complete ones.
        fetch("+refs/heads/*:refs/remotes/origin/*")?;
        let objects = root.join(ask(&["rev-parse", "--git-path", "objects"])?);
        let alternates = git_dir.join("objects/info/alternates");
        std::fs::write(&alternates, format!("{}\n", objects.display()))
            .map_err(|e| format!("{}: {e}", alternates.display()))?;
    }
    in_history(&["update-ref", "--no-deref", "HEAD", &head])?;
    Ok(Some(git_dir))
}

/// A check which fails reports it once: no second run with `python`.
pub fn runs_a_failing_python_command_once() -> Result<(), String> {
    let asked = RefCell::new(Vec::new());
    let result = mirror::run_python(|python| {
        asked.borrow_mut().push(python.to_owned());
        let mut command = Command::new(python);
        command.args(["-c", "raise SystemExit(1)"]);
        command
    });
    let asked = asked.into_inner();
    if result.is_err() && asked.len() == 1 {
        Ok(())
    } else {
        Err(format!("ran {asked:?}: {result:?}"))
    }
}

/// What, whether the clone has a commit of its own, and the commits of HEAD.
const SHALLOW_CLONES: [(&str, bool, &str); 2] = [
    ("HEAD is on origin", false, "2"),
    ("HEAD is not pushed yet", true, "3"),
];

/// From a depth-1 clone, `full_history` gets every commit of HEAD and the tags.
pub fn gets_the_history_of_a_shallow_clone() -> Result<(), String> {
    for (what, unpushed, commits) in SHALLOW_CLONES {
        let tmp = tempfile::tempdir().map_err(|e| format!("temporary directory: {e}"))?;
        let (origin, clone) = (tmp.path().join("origin"), tmp.path().join("clone"));
        git(tmp.path(), &["init", "--quiet", "origin"])?;
        commit(&origin, "first")?;
        git(&origin, &["tag", "--no-sign", "v0.1.0"])?;
        commit(&origin, "second")?;
        git(
            tmp.path(),
            &[
                "clone",
                "--quiet",
                "--no-local",
                "--depth",
                "1",
                "origin",
                "clone",
            ],
        )?;
        if unpushed {
            commit(&clone, "local")?;
        }

        let history = full_history(&clone, tmp.path())
            .map_err(|e| format!("{what}: {e}"))?
            .ok_or_else(|| format!("{what}: the clone is not shallow"))?;
        let history = history.to_string_lossy();
        let in_history = |args: &[&str]| {
            git(
                tmp.path(),
                &[&["--git-dir", history.as_ref()], args].concat(),
            )
        };
        let found = (
            in_history(&["rev-list", "--count", "HEAD"])?,
            in_history(&["describe", "--tags", "--abbrev=0"])?,
        );
        if found != (commits.to_owned(), "v0.1.0".to_owned()) {
            return Err(format!("{what}: (commits, last tag) = {found:?}"));
        }
    }
    Ok(())
}

fn commit(repository: &Path, message: &str) -> Result<(), String> {
    git(
        repository,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--no-verify",
            "--allow-empty",
            "-m",
            message,
        ],
    )
    .map(drop)
}
