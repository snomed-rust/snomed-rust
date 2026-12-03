//! Fuzzes RF2 release file name parsing (`spec/03-file-naming.md`).
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_rf2::ReleaseFileName;

fuzz_target!(|data: &str| {
    if let Ok(name) = ReleaseFileName::parse(data) {
        assert!(!name.content_type.is_empty());
        assert!(!name.country_namespace.is_empty());
        if let Some(code) = &name.language_code {
            assert!(code.split('-').all(|subtag| !subtag.is_empty()));
        }
        assert_eq!(format!("{}.txt", name.file_stem()), data);
    }
});
