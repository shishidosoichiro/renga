//! Checks the layer rules in the Layers section of ARCHITECTURE.md.
//!
//! The check is textual: it reads the source of each layer and looks for
//! code that the layer must not contain. Comment lines are skipped, so doc
//! comments may still name what they describe. A token matches only where
//! it starts a name, so `io::` does not match `ratio::`.

use std::path::{Path, PathBuf};

use walkdir::WalkDir;

/// A rule from the Layers section: its name, and the tokens that break it.
struct Rule {
    name: &'static str,
    tokens: &'static [&'static str],
}

const PRINTING: Rule = Rule {
    name: "only the commands and entry layers print",
    tokens: &[
        "print!",
        "println!",
        "eprint!",
        "eprintln!",
        "dbg!",
        "stdout(",
        "stderr(",
    ],
};

const CLOCK: Rule = Rule {
    name: "only the commands layer reads the clock",
    tokens: &["::now(", "elapsed(", "TimeZone::system"],
};

const DOMAIN_TOUCHES_NOTHING: Rule = Rule {
    name: "the domain touches no files, environment, or processes",
    tokens: &[
        "std::fs",
        "fs::",
        "std::env",
        "env::",
        "std::io",
        "io::",
        "std::process",
        "process::",
        "walkdir",
    ],
};

const STORE_TOUCHES_ONLY_FILES: Rule = Rule {
    name: "the store touches only the filesystem and the current directory",
    tokens: &[
        "env::var",
        "env::args",
        "process::",
        "Command::new",
        "stdin(",
    ],
};

const NOTHING_ABOVE_THE_STORE: Rule = Rule {
    name: "the store uses no layer above it",
    tokens: &["crate::commands", "commands::", "crate::cli", "cli::"],
};

/// The domain may refer to the crate only through `crate::domain`.
const DOMAIN_USES_NO_OTHER_MODULE: &str = "the domain depends on no other module of the crate";

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = WalkDir::new(dir)
        .into_iter()
        .map(|entry| entry.unwrap().into_path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no Rust files in {}", dir.display());
    files
}

/// Whether `token` occurs in `line`. A token that begins with a name, such
/// as `io::`, must also begin a name there: not right after a letter, digit,
/// or `_`.
fn starts_a_name(line: &str, token: &str) -> bool {
    let is_name_char = |c: char| c.is_alphanumeric() || c == '_';
    let begins_with_name = token.starts_with(is_name_char);
    line.match_indices(token).any(|(at, _)| {
        !begins_with_name || !line[..at].chars().next_back().is_some_and(is_name_char)
    })
}

/// Whether `line` refers to a module of the crate other than the domain.
fn uses_another_module(line: &str) -> bool {
    line.match_indices("crate::").any(|(at, token)| {
        let rest = &line[at + token.len()..];
        !rest.starts_with("domain") && !rest.starts_with("{domain")
    }) || line.contains("super::super::")
}

/// Every line of the layer's source that breaks a rule, as
/// `file:line: rule (token): code`. A line is reported once, for the first
/// rule it breaks.
fn violations(layer: &str, rules: &[Rule], domain_only: bool) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for file in rust_files(&root.join("src").join(layer)) {
        let source = std::fs::read_to_string(&file).unwrap();
        let shown = file.strip_prefix(root).unwrap().display().to_string();
        for (number, line) in source.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            let broken = rules
                .iter()
                .find_map(|rule| {
                    rule.tokens
                        .iter()
                        .find(|token| starts_a_name(line, token))
                        .map(|token| format!("{} (`{token}`)", rule.name))
                })
                .or_else(|| {
                    (domain_only && uses_another_module(line))
                        .then(|| DOMAIN_USES_NO_OTHER_MODULE.to_string())
                });
            if let Some(broken) = broken {
                found.push(format!("{shown}:{}: {broken}: {}", number + 1, line.trim()));
            }
        }
    }
    found
}

#[test]
fn the_domain_has_no_side_effects_and_uses_no_other_layer() {
    let found = violations("domain", &[PRINTING, CLOCK, DOMAIN_TOUCHES_NOTHING], true);
    assert!(
        found.is_empty(),
        "the domain breaks the rules in ARCHITECTURE.md, Layers:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_store_neither_prints_nor_reads_the_clock_nor_uses_a_higher_layer() {
    let found = violations(
        "store",
        &[
            PRINTING,
            CLOCK,
            STORE_TOUCHES_ONLY_FILES,
            NOTHING_ABOVE_THE_STORE,
        ],
        false,
    );
    assert!(
        found.is_empty(),
        "the store breaks the rules in ARCHITECTURE.md, Layers:\n{}",
        found.join("\n")
    );
}
