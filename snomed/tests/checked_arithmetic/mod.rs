//! Production code carries no saturating, wrapping, or overflowing
//! arithmetic, no unwrapped checked result, and no parse whose error is
//! discarded for a default (`spec/rust-checked-arithmetic/`, RCA-ENF-5
//! and RCA-ENF-7), and the lints it lists are configured (RCA-ENF-1 and
//! RCA-ENF-2).
//!
//! The policy states these as `rg` searches CI must run. No lint catches
//! them, so they live here as a test instead: `cargo test` runs it in
//! every CI job that tests, with no tool beyond the workspace's own, and
//! a regex-free scanner keeps the zero-dependency rule intact.
//!
//! "Production code" is each workspace crate's `src/**/*.rs` up to its
//! `#[cfg(test)]` module, which this workspace always places last; a
//! file with a second `#[cfg(test)]` fails here, because the code after
//! the first one would otherwise escape the scan.

#![expect(
    clippy::string_slice,
    reason = "RCA-EXC-5: test helpers that slice at offsets `find` returned"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// The marker RCA-ENF-7 accepts on a deliberate absent-only default.
const ABSENT_ONLY: &str = "RCA-IN-3: absent only";

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The identifier starting at byte `start`, if one does.
fn word_at(text: &str, start: usize) -> &str {
    let rest = &text[start..];
    let end = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
    &rest[..end]
}

/// Every whole identifier in `text`, with its byte offset.
fn identifiers(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut previous_is_word = false;
    for (i, c) in text.char_indices() {
        if is_word(c) && !previous_is_word {
            out.push((i, word_at(text, i)));
        }
        previous_is_word = is_word(c);
    }
    out
}

/// The text from `start` up to (not including) the next `;` — the
/// `[^;]*?` span the policy's searches allow between their two halves.
fn statement_from(text: &str, start: usize) -> &str {
    let rest = &text[start..];
    &rest[..rest.find(';').unwrap_or(rest.len())]
}

/// Whether `span` contains `.name` where `name` is a whole identifier in
/// `names`, after optional whitespace following a `)` when `after_paren`.
fn calls_method(span: &str, names: &[&str], after_paren: bool) -> bool {
    span.match_indices('.').any(|(dot, _)| {
        if after_paren && !span[..dot].trim_end().ends_with(')') {
            return false;
        }
        names.contains(&word_at(&span[dot..][1..], 0))
    })
}

/// One finding: the line it starts on, the rule, and the identifier
/// that triggered it.
fn scan(production: &str) -> Vec<(usize, &'static str, String)> {
    let line_of = |pos: usize| production[..pos].split('\n').count();
    // The marker may sit on the hit's own line or the line above it.
    let marked = |pos: usize| {
        let before = &production[..pos];
        let line_start = before.rfind('\n').unwrap_or(0);
        let previous_start = before[..line_start].rfind('\n').unwrap_or(0);
        let rest_of_line = production[pos..].split('\n').next().unwrap_or("");
        before[previous_start..].contains(ABSENT_ONLY) || rest_of_line.contains(ABSENT_ONLY)
    };
    let mut found = Vec::new();
    for (pos, word) in identifiers(production) {
        let after = &production[pos..][word.len()..];
        // RCA-ENF-5, first search: `-w (saturating|wrapping|overflowing)_\w+`.
        for prefix in ["saturating_", "wrapping_", "overflowing_"] {
            if word.len() > prefix.len() && word.starts_with(prefix) {
                found.push((
                    line_of(pos),
                    "RCA-ENF-5 (RCA-INT-4, RCA-INT-5)",
                    word.to_string(),
                ));
            }
        }
        // RCA-ENF-5, second search: an unwrapped checked result.
        if word.starts_with("checked_") && after.starts_with('(') {
            let span = statement_from(production, pos);
            let unwraps = ["unwrap", "expect", "unwrap_unchecked", "unwrap_or_default"];
            if calls_method(span, &unwraps, true) {
                found.push((
                    line_of(pos),
                    "RCA-ENF-5 (unwrapped checked result)",
                    word.to_string(),
                ));
            }
        }
        let defaults = ["unwrap_or", "unwrap_or_default", "unwrap_or_else"];
        // RCA-ENF-7, first search: `.parse()` whose error becomes a value.
        if word == "parse"
            && production[..pos].ends_with('.')
            && (after.starts_with("()") || after.starts_with("::<"))
        {
            let span = statement_from(production, pos);
            let discards = span.contains(".ok()") || calls_method(span, &defaults, false);
            if discards && !marked(pos) {
                found.push((
                    line_of(pos),
                    "RCA-ENF-7 (RCA-IN-2, RCA-IN-3)",
                    word.to_string(),
                ));
            }
        }
        // RCA-ENF-7, second search: a lookup made `.ok()` then defaulted.
        let lookups = ["var", "var_os", "get", "get_param", "query"];
        if lookups.contains(&word) && after.starts_with('(') {
            let span = statement_from(production, pos);
            if let Some(ok) = span.find(".ok()") {
                if calls_method(&span[ok..], &defaults, false) && !marked(pos) {
                    found.push((
                        line_of(pos),
                        "RCA-ENF-7 (RCA-IN-2, RCA-IN-3)",
                        word.to_string(),
                    ));
                }
            }
        }
    }
    found
}

/// The production part of one source file, or an error naming why the
/// boundary cannot be trusted.
fn production_part(text: &str) -> Result<&str, &'static str> {
    let marker = "#[cfg(test)]";
    match text.match_indices(marker).count() {
        0 => Ok(text),
        1 => Ok(&text[..text.find(marker).unwrap_or(text.len())]),
        _ => Err("more than one #[cfg(test)]: keep one test module, last"),
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// The workspace members, read from the root manifest's `members` list.
fn workspace_members(manifest: &str) -> Vec<String> {
    let Some(start) = manifest.find("members = [") else {
        return Vec::new();
    };
    let block = &manifest[start..];
    let block = &block[..block.find(']').unwrap_or(block.len())];
    block
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

#[test]
fn production_code_passes_the_checked_arithmetic_greps() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    if !root.join("spec").is_dir() {
        return; // A packaged crate has no workspace around it.
    }
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let members = workspace_members(&manifest);
    assert!(
        members.len() >= 9,
        "workspace members not found: {members:?}"
    );

    let mut files = Vec::new();
    for member in &members {
        rust_files(&root.join(member).join("src"), &mut files);
    }
    files.sort();
    assert!(!files.is_empty());

    let mut problems = Vec::new();
    for path in &files {
        let text = fs::read_to_string(path).unwrap();
        let shown = path.strip_prefix(&root).unwrap_or(path).display();
        match production_part(&text) {
            Err(why) => problems.push(format!("{shown}: {why}")),
            Ok(production) => {
                for (line, rule, word) in scan(production) {
                    problems.push(format!("{shown}:{line}: {rule}: `{word}`"));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "spec/rust-checked-arithmetic violations in {} files scanned:\n{}",
        files.len(),
        problems.join("\n")
    );
}

/// RCA-ENF-1 and RCA-ENF-2 list what the workspace must configure. A lint
/// missing from the manifest reports nothing, so compare the lists here.
#[test]
fn the_lint_configuration_is_what_the_spec_lists() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    if !root.join("spec").is_dir() {
        return; // A packaged crate has no workspace around it.
    }
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap();
    let spec = read("spec/rust-checked-arithmetic/enforcement-and-testing.md");
    let manifest = read("Cargo.toml");
    let clippy = read("clippy.toml");
    let missing = |marker: &str, config: &str| -> Vec<String> {
        let (_, block) = spec.split_once(marker).unwrap();
        let (block, _) = block.split_once("```").unwrap();
        let settings = block.lines().map(str::trim);
        let settings: Vec<&str> = settings
            .filter(|line| line.contains(" = ") && !line.starts_with('#'))
            .collect();
        assert!(settings.len() > 5, "no settings found after `{marker}`");
        let present = |setting: &str| config.lines().any(|line| line.trim() == setting);
        let absent = settings.into_iter().filter(|setting| !present(setting));
        absent.map(str::to_string).collect()
    };
    let none: [&str; 0] = [];
    assert_eq!(missing("[workspace.lints.clippy]\n", &manifest), none);
    assert_eq!(missing("in `clippy.toml`:\n\n  ```toml\n", &clippy), none);

    for member in workspace_members(&manifest) {
        let manifest = read(&format!("{member}/Cargo.toml"));
        assert!(
            manifest.contains("[lints]\nworkspace = true"),
            "{member} does not take the workspace lints"
        );
    }
}

/// The scanner itself: each search finds what it exists to find, and
/// leaves alone what it must not flag. (This file is under `tests/`, so
/// outside the scan; the operators are still spelled in parts, so a plain
/// `rg` for them over the tree finds production code only.)
#[test]
fn the_scanner_finds_each_violation_and_nothing_else() {
    let flagged = |src: &str| -> Vec<&'static str> {
        scan(src).into_iter().map(|(_, rule, _)| rule).collect()
    };
    let sat = ["satur", "ating_add"].concat();
    let wrap = ["wrap", "ping_mul"].concat();
    let over = ["overflow", "ing_sub"].concat();
    for op in [&sat, &wrap, &over] {
        let src = format!("fn f(a: u8) -> u8 {{\n    a.{op}(1)\n}}\n");
        assert_eq!(scan(&src).len(), 1, "{src}");
        assert_eq!(scan(&src)[0].0, 2, "line number");
    }
    // The prefix alone, and a longer identifier merely containing it, pass.
    assert!(flagged("let wrapping_ = 1; let unwrapping_x = 2;").is_empty());

    let checked = ["checked", "_add"].concat();
    for tail in [".unwrap()", ".expect(\"x\")", "\n    .unwrap_or_default()"] {
        let src = format!("let x = a.{checked}(b){tail};");
        assert_eq!(
            flagged(&src),
            ["RCA-ENF-5 (unwrapped checked result)"],
            "{src}"
        );
    }
    // Handled checked results pass: `?`, `ok_or`, and a fallback that the
    // policy lists for review rather than failing.
    for tail in ["?", ".ok_or(E)?", ".unwrap_or(0)"] {
        assert!(flagged(&format!("let x = a.{checked}(b){tail};")).is_empty());
    }
    // A `;` ends the span: an unwrap in the next statement is not this one's.
    assert!(flagged(&format!("let x = a.{checked}(b)?; y.unwrap();")).is_empty());

    let parse = ["par", "se"].concat();
    for tail in [
        "().ok()",
        "::<u32>().unwrap_or(0)",
        "().unwrap_or_default()",
    ] {
        let src = format!("let n = s.{parse}{tail};");
        assert_eq!(flagged(&src), ["RCA-ENF-7 (RCA-IN-2, RCA-IN-3)"], "{src}");
    }
    assert!(flagged(&format!("let n = s.{parse}::<u32>()?;")).is_empty());
    assert!(
        flagged(&format!("let n = {parse}(s).ok();")).is_empty(),
        "free fn"
    );
    let marked = format!("// {ABSENT_ONLY}, default per spec/09 rule 1\nlet n = s.{parse}().ok();");
    assert!(flagged(&marked).is_empty());

    let src = "let v = env::var(\"X\").ok().unwrap_or_else(|| d());";
    assert_eq!(flagged(src), ["RCA-ENF-7 (RCA-IN-2, RCA-IN-3)"]);
    assert!(flagged("let v = map.get(&k).copied().unwrap_or(0);").is_empty());
}

#[test]
fn the_production_boundary_is_the_single_test_module() {
    assert_eq!(production_part("fn a() {}\n"), Ok("fn a() {}\n"));
    assert_eq!(
        production_part("fn a() {}\n#[cfg(test)]\nmod tests {}\n"),
        Ok("fn a() {}\n")
    );
    assert!(
        production_part("#[cfg(test)]\nfn h() {}\nfn b() {}\n#[cfg(test)]\nmod tests {}").is_err()
    );
    assert_eq!(
        workspace_members("[workspace]\nmembers = [\n    \"a\",\n    \"b-c\",\n]\n"),
        ["a", "b-c"]
    );
    assert!(workspace_members("[package]\n").is_empty());
}
