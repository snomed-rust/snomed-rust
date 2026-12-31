//! Every `spec/NN rule M` citation in the repository names a rule that
//! exists.
//!
//! Code and docs cite spec rules by number (CLAUDE.md rule 1), and rule
//! lists get renumbered when a rule is inserted — twice in one day, while
//! this workspace's ECL and benchmark specs were being extended. A stale
//! citation is invisible: it reads correctly and points at the wrong rule,
//! or at none. This walks the repository and checks them all.
//!
//! It is a test rather than a script so `cargo test` runs it, needing no
//! tool the workspace doesn't already require.

#![expect(
    clippy::string_slice,
    reason = "RCA-EXC-5: test helpers that slice at offsets `find` returned"
)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The repository root, or `None` when this test runs from a packaged
/// crate (where `spec/` isn't shipped) — in which case there is nothing to
/// check and the test passes.
fn repo_root() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    root.join("spec").is_dir().then_some(root)
}

/// Top-level numbered list items in a markdown file: `1. `, `2. `, …
fn numbered_items(text: &str) -> HashSet<u32> {
    text.lines()
        .filter_map(|line| {
            let digits: String = line.chars().take_while(|c| c.is_ascii_digit()).collect();
            let rest = &line[digits.len()..];
            (!digits.is_empty() && rest.starts_with(". "))
                .then(|| digits.parse().ok())
                .flatten()
        })
        .collect()
}

fn markdown_and_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // Skip build output, frontend dependencies, generated fuzz output,
        // and verbatim archives, whose citations were correct when written
        // and are history now.
        if name == "target"
            || name == ".git"
            || name == "node_modules"
            || name.contains("archive")
            || (dir.file_name().and_then(|n| n.to_str()) == Some("fuzz")
                && (name == "corpus" || name == "artifacts"))
        {
            continue;
        }
        if path.is_dir() {
            markdown_and_rust_files(&path, out);
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("md") | Some("rs")
        ) {
            out.push(path);
        }
    }
}

/// `spec/09` -> `09-versioning.md`; `spec/rust-bench.md` -> itself. A bare
/// number resolves to the shortest matching file, so `spec/10` is
/// `10-ecl.md` rather than the split-off `10-ecl-filters.md`. The one
/// exception is `spec/07`, whose two files both define rules 1-5: the bare
/// shorthand is the relationship file (the original `07`), and the
/// identifier file must be cited by its full name, `spec/07-identifier-file`.
fn resolve<'a>(token: &str, specs: &'a HashMap<String, HashSet<u32>>) -> Option<&'a str> {
    if let Some((name, _)) = specs.get_key_value(token) {
        return Some(name);
    }
    if token == "07" {
        return specs
            .get_key_value("07-relationship-file.md")
            .map(|(k, _)| k.as_str());
    }
    let with_ext = format!("{token}.md");
    if specs.contains_key(&with_ext) {
        return specs.get_key_value(&with_ext).map(|(k, _)| k.as_str());
    }
    specs
        .keys()
        .filter(|name| name.starts_with(&format!("{token}-")))
        .min_by_key(|name| name.len())
        .map(String::as_str)
}

/// The first line's worth of `text` and the lines it wraps onto, joined
/// with single spaces and without their comment markers, so a citation
/// split across lines reads like any other.
fn unwrapped(text: &str) -> String {
    text.lines()
        .take(4)
        .map(|line| {
            let line = line.trim();
            ["///", "//!", "//"]
                .iter()
                .find_map(|marker| line.strip_prefix(marker))
                .unwrap_or(line)
                .trim()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The number `text` starts with, and what follows it.
fn leading_number(text: &str) -> Option<(u32, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, rest) = text.split_at_checked(end)?;
    Some((number.parse().ok()?, rest))
}

/// The rule numbers of a list such as `1, 2, and 5`, `3/5`, or `5-7`.
fn listed_rules(mut text: &str) -> Vec<u32> {
    let mut rules = Vec::new();
    while let Some((first, rest)) = leading_number(text) {
        rules.push(first);
        text = rest;
        let range_end = ["-", "\u{2013}"]
            .iter()
            .find_map(|dash| text.strip_prefix(dash))
            .and_then(leading_number);
        if let Some((last, rest)) = range_end {
            // No rule list is this long; a wider "range" is checked by its ends.
            let inner = first.saturating_add(1)..last.min(first.saturating_add(100));
            rules.extend(inner);
            rules.push(last);
            text = rest;
        }
        let Some(rest) = [", and ", ", ", " and ", "/"]
            .iter()
            .find_map(|separator| text.strip_prefix(separator))
        else {
            break;
        };
        text = rest;
    }
    rules
}

/// Every `(spec, rule)` cited in `text`: `spec/<token>` and the `rule <n>` or
/// `rules <list>` within the next few words — the shapes citations take
/// throughout this repository.
fn citations(text: &str) -> Vec<(String, u32)> {
    let mut found = Vec::new();
    for (index, _) in text.match_indices("spec/") {
        let tail = unwrapped(&text[index.saturating_add("spec/".len())..]);
        let token: String = tail
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.' || *c == '/')
            .collect();
        let token = token.trim_end_matches(['.', '/']).to_string();
        let window: String = tail.chars().take(token.len().saturating_add(30)).collect();
        let Some((rule_at, word)) = [" rule ", " rules "]
            .iter()
            .filter_map(|word| window.find(word).map(|at| (at, word)))
            .min()
        else {
            continue;
        };
        // A citation may name a rule the *other* spec in the same
        // sentence defines; only flag when the resolved file is
        // unambiguous.
        if window[..rule_at].contains("spec/") {
            continue;
        }
        let list = &tail[rule_at.saturating_add(word.len())..];
        let rules = if *word == " rule " {
            leading_number(list)
                .map(|(rule, _)| rule)
                .into_iter()
                .collect()
        } else {
            listed_rules(list)
        };
        found.extend(rules.into_iter().map(|rule| (token.clone(), rule)));
    }
    found
}

#[test]
fn plural_and_wrapped_citations_name_every_rule() {
    let rules = |text: &str| -> Vec<u32> {
        citations(text)
            .into_iter()
            .map(|(token, rule)| {
                assert_eq!(token, "09", "{text}");
                rule
            })
            .collect()
    };
    // The text is split so that this file's own walk does not read it.
    let cite = |rest: &str| rules(&format!("(spec{}09{rest}", '/'));
    assert_eq!(cite(" rule 7)"), [7]);
    assert_eq!(cite(" rules 3 and 5)"), [3, 5]);
    assert_eq!(cite("` rules 5\u{2013}7)."), [5, 6, 7]);
    assert_eq!(cite(" rules 5-6): 12 rows"), [5, 6]);
    assert_eq!(cite(" rules 1, 2, 3, 5, and 7: the"), [1, 2, 3, 5, 7]);
    assert_eq!(cite(" rules 3/5 both"), [3, 5]);
    assert_eq!(cite(" history rules 3 and 6), so"), [3, 6]);
    assert_eq!(cite(" rules\n/// 8, 9,\n    //! and 10)"), [8, 9, 10]);
    assert_eq!(cite(" rule\n// 4)"), [4]);
    assert_eq!(cite(" — two rules — enable"), []);
}

#[test]
fn every_spec_rule_citation_names_a_rule_that_exists() {
    let Some(root) = repo_root() else { return };

    let mut specs: HashMap<String, HashSet<u32>> = HashMap::new();
    for entry in fs::read_dir(root.join("spec"))
        .expect("spec/ is readable")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("md") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            specs.insert(name, numbered_items(&fs::read_to_string(&path).unwrap()));
        } else if path.is_dir() {
            let index = path.join("index.md");
            if index.is_file() {
                let dir_name = path.file_name().unwrap().to_string_lossy().into_owned();
                let rules = numbered_items(&fs::read_to_string(&index).unwrap());
                specs.insert(format!("{dir_name}/index.md"), rules.clone());
                specs.insert(dir_name, rules);
            }
        }
    }
    assert!(specs.len() > 10, "found {} spec files", specs.len());

    let mut files = Vec::new();
    markdown_and_rust_files(&root, &mut files);

    let mut checked = 0_i32;
    let mut problems = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        // The changelog and the task list name a spec as it was called when
        // they were written.
        let history = file
            .file_name()
            .is_some_and(|name| name == "CHANGELOG.md" || name == "tasks.md");
        for (mut token, rule) in citations(&text) {
            if history {
                token = token.replace("15-random", "15-fake");
            }
            checked += 1_i32;
            match resolve(&token, &specs) {
                None => problems.push(format!("{}: unknown spec `{token}`", file.display())),
                // Rule 0 exists only in spec/10 and sorts before 1.
                Some(name)
                    if !(rule == 0 && name == "10-ecl.md") && !specs[name].contains(&rule) =>
                {
                    problems.push(format!(
                        "{}: cites `spec/{token} rule {rule}`, but {name} defines rules {:?}",
                        file.display(),
                        {
                            let mut v: Vec<_> = specs[name].iter().copied().collect();
                            v.sort_unstable();
                            v
                        }
                    ))
                }
                _ => {}
            }
        }
    }

    assert!(
        checked > 50_i32,
        "expected the repository to cite many rules, found {checked}"
    );
    assert!(
        problems.is_empty(),
        "stale spec citations:\n  {}",
        problems.join("\n  ")
    );
}

#[test]
fn bare_spec_07_means_the_relationship_file() {
    let mut specs: HashMap<String, HashSet<u32>> = HashMap::new();
    for name in [
        "07-identifier-file.md",
        "07-relationship-file.md",
        "10-ecl.md",
    ] {
        specs.insert(name.to_string(), HashSet::new());
    }
    assert_eq!(resolve("07", &specs), Some("07-relationship-file.md"));
    assert_eq!(
        resolve("07-identifier-file", &specs),
        Some("07-identifier-file.md")
    );
    assert_eq!(resolve("10", &specs), Some("10-ecl.md"));
    // A name ending in "s" is a name, not a plural.
    specs.insert("release-binaries".to_string(), HashSet::new());
    assert_eq!(
        resolve("release-binaries", &specs),
        Some("release-binaries")
    );
}

#[test]
fn citation_walker_skips_generated_fuzz_corpora_and_artifacts() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "snomed-spec-citations-{}-{nanos}",
        std::process::id()
    ));
    let corpus_file = root.join("fuzz/corpus/ecl_parse/seed.rs");
    let artifact_file = root.join("fuzz/artifacts/ecl_parse/crash.md");
    let target_file = root.join("fuzz/fuzz_targets/target.rs");
    for file in [&corpus_file, &artifact_file, &target_file] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }

    let mut found = Vec::new();
    markdown_and_rust_files(&root, &mut found);
    let _ = fs::remove_dir_all(&root);

    assert_eq!(found, vec![target_file]);
}
