//! The facade's features, per spec/01-overview.md "Facade features".

#[test]
fn default_is_every_library_crate_and_leaves_clap_out() {
    let manifest = include_str!("../../Cargo.toml");
    let line = |key: &str| {
        manifest
            .lines()
            .find(|l| l.starts_with(key))
            .unwrap_or_else(|| panic!("no `{key}` line"))
    };
    let default = line("default = ");
    for feature in ["rf2", "store", "ecl", "fhir", "owl", "classify", "fake"] {
        assert!(default.contains(&format!("\"{feature}\"")), "{feature}");
    }
    assert!(!default.contains("cli"));
    assert!(!default.contains("regex"));
    assert_eq!(line("full = "), r#"full = ["default", "cli", "regex"]"#);
}
