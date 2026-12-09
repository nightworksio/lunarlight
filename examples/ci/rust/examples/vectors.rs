//! The fixture's vector runner, written from Lunarlight's vectors/README.md
//! alone, as a project that holds its own code to its vectors writes one:
//!
//! ```sh
//! cargo run --example vectors -- <vectors directory> <component> [<part>...]
//! ```
//!
//! It answers every case below the component's directory, or below each
//! part's, with `add`, and writes a line of JSON for each. Its exit status
//! is 0 when every case passed, 1 when one failed or there was none, and 2
//! when it could not run.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [directory, component, parts @ ..] = arguments.as_slice() else {
        eprintln!("usage: vectors <vectors directory> <component> [<part>...]");
        return ExitCode::from(2);
    };
    let root = Path::new(directory).join(component);
    let starts: Vec<PathBuf> = if parts.is_empty() {
        vec![root.clone()]
    } else {
        parts.iter().map(|part| root.join(part)).collect()
    };
    let mut cases = Vec::new();
    for start in &starts {
        if let Err(error) = collect(start, &mut cases) {
            eprintln!("vectors: {}: {error}", start.display());
            return ExitCode::from(2);
        }
    }
    cases.sort();
    let mut passed = !cases.is_empty();
    for path in &cases {
        let case = name(&root, path);
        let line = match answer(component, &case, path) {
            Ok(()) => json!({"component": component, "case": case, "outcome": "pass"}),
            Err(detail) => {
                passed = false;
                json!({"component": component, "case": case, "outcome": "fail", "detail": detail})
            }
        };
        println!("{line}");
    }
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Every `.json` file below `directory`, read from it as it is, passing over
/// each file and directory whose name begins with `.`.
fn collect(directory: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| name.starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            collect(&path, found)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            found.push(path);
        }
    }
    Ok(())
}

/// A case's name: its file's path below the component's directory, its
/// parts joined by `/`, without `.json`.
fn name(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path).with_extension("");
    let parts: Vec<String> = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}

/// Whether the case at `path` is in the format, of the one kind `add`
/// answers, and answered as its `expect` says, or why not.
fn answer(component: &str, case: &str, path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let vector: Value =
        serde_json::from_str(&text).map_err(|error| format!("not JSON: {error}"))?;
    let fields = vector.as_object().ok_or("a vector is an object")?;
    let mut keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if keys != ["case", "component", "expect", "input"] {
        return Err(format!(
            "its keys are {keys:?}, not component, case, input and expect"
        ));
    }
    if vector["component"] != component || vector["case"] != case {
        return Err("its component or its case is not its path".to_owned());
    }
    if !case.starts_with("sum/") {
        return Err("add answers the kind sum alone".to_owned());
    }
    let input = vector["input"]
        .as_object()
        .ok_or("its input is an object")?;
    let mut given: Vec<&str> = input.keys().map(String::as_str).collect();
    given.sort_unstable();
    if given != ["a", "b"] {
        return Err(format!("the input of a sum is a and b, not {given:?}"));
    }
    let (Some(a), Some(b)) = (input["a"].as_i64(), input["b"].as_i64()) else {
        return Err("a and b are integers".to_owned());
    };
    let sum = std::panic::catch_unwind(|| kit_fixture::add(a, b))
        .map_err(|_| "add panicked".to_owned())?;
    let answered = json!({"ok": {"sum": sum}});
    if answered == vector["expect"] {
        Ok(())
    } else {
        Err(format!(
            "expected {}, answered {answered}",
            vector["expect"]
        ))
    }
}
