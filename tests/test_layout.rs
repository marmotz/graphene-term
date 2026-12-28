#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! Keeps the unit tests out of the source files: a test module of `src/` is declared
//! with `mod tests;` and lives in its own file.

use std::fs;
use std::path::{Path, PathBuf};

/// The line numbers (from 1) of the test modules written inline in `source`.
fn inline_test_modules(source: &str) -> Vec<usize> {
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    lines
        .iter()
        .enumerate()
        .filter(|(index, line)| {
            let Some(name) = inline_module_name(line) else {
                return false;
            };
            let gated = lines[..*index]
                .iter()
                .rev()
                .take_while(|above| above.starts_with("#[") || above.starts_with("//"))
                .any(|above| is_test_gate(above));
            gated || matches!(name, "tests" | "testing")
        })
        .map(|(index, _)| index + 1)
        .collect()
}

/// The name of the module whose body starts on this line.
fn inline_module_name(line: &str) -> Option<&str> {
    let declaration = line.strip_suffix('{')?.trim_end();
    let (visibility, name) = declaration.rsplit_once("mod ")?;
    let visibility = visibility.trim();
    let is_visibility = visibility.is_empty() || visibility.starts_with("pub");
    let is_name = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    (is_visibility && is_name).then_some(name)
}

fn is_test_gate(attribute: &str) -> bool {
    attribute.starts_with("#[cfg(")
        && attribute
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| word == "test")
}

fn rust_files(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn test_modules_of_the_sources_live_in_their_own_files() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty());

    let inline: Vec<String> = files
        .iter()
        .flat_map(|path| {
            inline_test_modules(&fs::read_to_string(path).unwrap())
                .into_iter()
                .map(move |line| format!("{}:{line}", path.display()))
        })
        .collect();

    assert!(
        inline.is_empty(),
        "move these test modules to their own file (`mod tests;`):\n{}",
        inline.join("\n")
    );
}

#[test]
fn inline_test_modules_are_found() {
    let gated = "#[cfg(test)]\nmod tests {\n}\n";
    let helpers = "/// Helpers.\n#[cfg(all(test, unix))]\npub(crate) mod fake {\n}\n";
    let unnamed_gate = "pub mod testing {\n}\n";
    let nested = "mod system {\n    #[cfg(test)]\n    mod tests {\n    }\n}\n";

    assert_eq!(inline_test_modules(gated), [2]);
    assert_eq!(inline_test_modules(helpers), [3]);
    assert_eq!(inline_test_modules(unnamed_gate), [1]);
    assert_eq!(inline_test_modules(nested), [3]);
}

#[test]
fn declarations_and_other_modules_are_accepted() {
    let declared = "#[cfg(test)]\nmod tests;\n";
    let code = "#[cfg(target_os = \"linux\")]\nmod system {\n}\n";
    let feature = "#[cfg(feature = \"latest\")]\nmod latest {\n}\n";

    assert!(inline_test_modules(declared).is_empty());
    assert!(inline_test_modules(code).is_empty());
    assert!(inline_test_modules(feature).is_empty());
}
