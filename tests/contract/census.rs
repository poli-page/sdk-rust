//! The contract mirror's census (`census/census.py`): the public methods,
//! params and error codes of the files `surface.map` names are those of the
//! contract, nothing missing and nothing extra.
//!
//! The script is the one of the commit `api-contract.pin` names, downloaded on
//! each run (`curl`), with its grammars installed in a throwaway venv (Python
//! 3.9+).

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RAW_MIRROR: &str = "https://raw.githubusercontent.com/poli-page/api-contract";

/// What the census reads for a Rust SDK, under the mirror's `census/`.
const CENSUS_FILES: [&str; 3] = ["census.py", "queries/rust.scm", "requirements.txt"];

/// A line added to a file of a copy of the SDK: at its end, or right after the
/// text `after`.
struct Edit {
    file: &'static str,
    after: Option<&'static str>,
    line: &'static str,
}

/// What, the edit of a copy of the SDK, and what the census then says.
type Case = (&'static str, Option<Edit>, &'static [&'static str]);

const CASES: [Case; 4] = [
    ("the SDK as it is", None, &[]),
    (
        "a fake public method",
        Some(Edit {
            file: "src/render.rs",
            after: None,
            line: "impl Render { pub fn fake_method(&self) {} }",
        }),
        &["src/render.rs:Render: extra method render.fake_method"],
    ),
    (
        "a fake code",
        Some(Edit {
            file: "src/error_codes.rs",
            after: None,
            line: "pub const FAKE_CODE: &str = \"FAKE_CODE\";",
        }),
        &["codes: extra FAKE_CODE"],
    ),
    (
        "a fake param",
        Some(Edit {
            file: "src/types/input.rs",
            after: Some("pub struct RenderInput {"),
            line: "pub fake_field: bool,",
        }),
        &[
            "src/render.rs:Render: render.pdf: extra param fake_field",
            "src/render.rs:Render: render.pdfStream: extra param fake_field",
            "src/render.rs:Render: render.document: extra param fake_field",
            "src/render.rs:Render: render.preview: extra param fake_field",
            "src/blocking/mod.rs:Render: render.pdf: extra param fake_field",
            "src/blocking/mod.rs:Render: render.pdfStream: extra param fake_field",
            "src/blocking/mod.rs:Render: render.document: extra param fake_field",
            "src/blocking/mod.rs:Render: render.preview: extra param fake_field",
        ],
    ),
];

/// Runs the census on this SDK, then on copies with one thing added, which it
/// must report: a census that reads nothing also passes.
pub fn check(contract: &str) -> Result<(), String> {
    // The copies are other working directories.
    let contract = std::path::absolute(contract).map_err(|e| format!("{contract}: {e}"))?;
    let tmp = tempfile::tempdir().map_err(|e| format!("temporary directory: {e}"))?;
    let (python, script) = install(tmp.path())?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    let mut failures = Vec::new();
    for (index, (what, edit, expected)) in CASES.into_iter().enumerate() {
        let sdk = match edit {
            None => root.to_path_buf(),
            Some(edit) => copy_with(root, &tmp.path().join(index.to_string()), &edit)?,
        };
        let problems = census(&python, &script, &sdk, &contract)?;
        if problems != expected {
            failures.push(format!(
                "{what}: expected {expected:#?}, the census says {problems:#?}"
            ));
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// Downloads the census of the pinned commit into `dir` and installs its
/// grammars: (the venv's python, `census.py`).
fn install(dir: &Path) -> Result<(PathBuf, PathBuf), String> {
    let sha = include_str!("../../api-contract.pin")
        .split_whitespace()
        .next()
        .ok_or("api-contract.pin is empty")?;
    let census = dir.join("census");
    for file in CENSUS_FILES {
        run(Command::new("curl")
            .args(["-fsSL", "--retry", "3", "--create-dirs", "-o"])
            .arg(census.join(file))
            .arg(format!("{RAW_MIRROR}/{sha}/census/{file}")))?;
    }

    let venv = dir.join("venv");
    let create = |python: &str| run(Command::new(python).args(["-m", "venv"]).arg(&venv));
    // Windows has no `python3`.
    create("python3").or_else(|first| create("python").map_err(|e| format!("{first}\n{e}")))?;
    let python = venv.join(if cfg!(windows) {
        "Scripts/python.exe"
    } else {
        "bin/python"
    });
    run(Command::new(&python)
        .args(["-m", "pip", "install", "--quiet", "--require-hashes", "-r"])
        .arg(census.join("requirements.txt")))?;
    Ok((python, census.join("census.py")))
}

/// Copies `src/` and `surface.map` into `to`, then makes `edit` there.
fn copy_with(root: &Path, to: &Path, edit: &Edit) -> Result<PathBuf, String> {
    let io = |e: std::io::Error| format!("copying the sources to {}: {e}", to.display());
    copy_dir(&root.join("src"), &to.join("src")).map_err(io)?;
    fs::copy(root.join("surface.map"), to.join("surface.map")).map_err(io)?;
    let file = to.join(edit.file);
    let source = fs::read_to_string(&file).map_err(io)?;
    let at = match edit.after {
        None => source.len(),
        Some(anchor) => source
            .find(anchor)
            .map(|start| start + anchor.len())
            .ok_or_else(|| format!("{}: no `{anchor}`", edit.file))?,
    };
    let (head, tail) = source.split_at(at);
    fs::write(&file, format!("{head}\n{}\n{tail}", edit.line)).map_err(io)?;
    Ok(to.to_path_buf())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The problems the census prints for the SDK at `sdk`: none when it exits 0.
fn census(
    python: &Path,
    script: &Path,
    sdk: &Path,
    contract: &Path,
) -> Result<Vec<String>, String> {
    let mut command = Command::new(python);
    command
        .arg(script)
        .current_dir(sdk)
        .env("POLI_CONTRACT", contract);
    let output = output_of(&mut command)?;
    let problems: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    // Exit 1 with nothing on stdout is a refusal to run (another format).
    match output.status.code() {
        Some(0) => Ok(problems),
        Some(1) if !problems.is_empty() => Ok(problems),
        _ => Err(describe(&command, &output)),
    }
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = output_of(command)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(describe(command, &output))
    }
}

fn output_of(command: &mut Command) -> Result<Output, String> {
    command
        .output()
        .map_err(|e| format!("cannot run {}: {e}", name(command)))
}

fn describe(command: &Command, output: &Output) -> String {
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
