//! RF2 text for a generated release, and writing it to disk (spec/15
//! rules 3 and 7).

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use snomed_core::components::{Concept, Description, Relationship};
use snomed_rf2::record::Rf2Record;
use snomed_rf2::refset::{LanguageRefsetMember, OwlExpressionRefsetMember, SimpleRefsetMember};

use crate::error::RandomError;
use crate::generate::RandomRelease;

/// One release file: its path relative to the release directory, and its
/// complete contents.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReleaseFile {
    /// The path under the release directory, `/`-separated, ending in an
    /// RF2 file name (spec/03).
    pub path: String,
    /// The header row and every data row, each ending in CRLF (spec/01).
    pub contents: String,
}

/// The header row of `R`'s file (spec/05..08).
fn header<R: Rf2Record>() -> String {
    let mut text = R::HEADER.join("\t");
    text.push_str("\r\n");
    text
}

/// `flag` as RF2's `active` column.
fn active(flag: bool) -> u8 {
    u8::from(flag)
}

impl RandomRelease {
    /// The release's files in a fixed order, each with its RF2 path in a
    /// Snapshot release laid out as International Edition releases are.
    ///
    /// ```
    /// use snomed_random::{generate, RandomOptions};
    ///
    /// let release = generate(&RandomOptions::default()).unwrap();
    /// let files = release.files();
    /// assert_eq!(
    ///     files[0].path,
    ///     "Snapshot/Terminology/sct2_Concept_Snapshot_INT_20250801.txt"
    /// );
    /// assert!(files[0]
    ///     .contents
    ///     .starts_with("id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\r\n"));
    /// ```
    pub fn files(&self) -> Vec<ReleaseFile> {
        let date = self.effective_time;
        let mut concepts = header::<Concept>();
        for row in &self.concepts {
            let _ = write!(
                concepts,
                "{}\t{}\t{}\t{}\t{}\r\n",
                row.id,
                row.effective_time,
                active(row.active),
                row.module_id,
                row.definition_status_id
            );
        }
        let mut descriptions = header::<Description>();
        for row in &self.descriptions {
            let _ = write!(
                descriptions,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n",
                row.id,
                row.effective_time,
                active(row.active),
                row.module_id,
                row.concept_id,
                row.language_code,
                row.type_id,
                row.term,
                row.case_significance_id
            );
        }
        let mut relationships = header::<Relationship>();
        for row in &self.relationships {
            let _ = write!(
                relationships,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n",
                row.id,
                row.effective_time,
                active(row.active),
                row.module_id,
                row.source_id,
                row.destination_id,
                row.relationship_group,
                row.type_id,
                row.characteristic_type_id,
                row.modifier_id
            );
        }
        let mut owl = header::<OwlExpressionRefsetMember>();
        for row in &self.owl_members {
            let core = &row.core;
            let _ = write!(
                owl,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n",
                core.id,
                core.effective_time,
                active(core.active),
                core.module_id,
                core.refset_id,
                core.referenced_component_id,
                row.owl_expression
            );
        }
        let mut language = header::<LanguageRefsetMember>();
        for row in &self.language_members {
            let core = &row.core;
            let _ = write!(
                language,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\r\n",
                core.id,
                core.effective_time,
                active(core.active),
                core.module_id,
                core.refset_id,
                core.referenced_component_id,
                row.acceptability_id
            );
        }
        let mut simple = header::<SimpleRefsetMember>();
        for row in &self.simple_members {
            let core = &row.core;
            let _ = write!(
                simple,
                "{}\t{}\t{}\t{}\t{}\t{}\r\n",
                core.id,
                core.effective_time,
                active(core.active),
                core.module_id,
                core.refset_id,
                core.referenced_component_id
            );
        }
        [
            ("Terminology/sct2_Concept_Snapshot_INT", concepts),
            ("Terminology/sct2_Description_Snapshot-en_INT", descriptions),
            ("Terminology/sct2_Relationship_Snapshot_INT", relationships),
            ("Terminology/sct2_sRefset_OWLExpressionSnapshot_INT", owl),
            (
                "Refset/Language/der2_cRefset_LanguageSnapshot-en_INT",
                language,
            ),
            ("Refset/Content/der2_Refset_SimpleSnapshot_INT", simple),
        ]
        .into_iter()
        .map(|(stem, contents)| ReleaseFile {
            path: format!("Snapshot/{stem}_{date}.txt"),
            contents,
        })
        .collect()
    }

    /// Writes [`RandomRelease::files`] under `dir`, creating directories as
    /// needed, and returns the paths written.
    ///
    /// # Errors
    ///
    /// [`RandomError::Io`] naming the first file that could not be written.
    /// A file that already exists is never overwritten (spec/15 rule 7); the
    /// files written before the failure are left in place.
    ///
    /// ```
    /// use std::io::ErrorKind;
    /// use snomed_random::{generate, RandomError, RandomOptions};
    ///
    /// let dir = std::env::temp_dir().join(format!("snomed-random-write-{}", std::process::id()));
    /// # let _ = std::fs::remove_dir_all(&dir);
    /// let release = generate(&RandomOptions::default()).unwrap();
    /// let paths = release.write_snapshot(&dir).unwrap();
    /// assert!(paths.iter().all(|p| p.is_file()));
    ///
    /// // A second write into the same directory refuses to overwrite.
    /// match release.write_snapshot(&dir) {
    ///     Err(RandomError::Io { source, .. }) => assert_eq!(source.kind(), ErrorKind::AlreadyExists),
    ///     other => panic!("{other:?}"),
    /// }
    /// # std::fs::remove_dir_all(&dir).unwrap();
    /// ```
    pub fn write_snapshot(&self, dir: &Path) -> Result<Vec<PathBuf>, RandomError> {
        let mut written = Vec::new();
        for file in self.files() {
            let path = dir.join(&file.path);
            write_new(&path, &file.contents).map_err(|source| RandomError::Io {
                path: path.clone(),
                source,
            })?;
            written.push(path);
        }
        Ok(written)
    }
}

/// Creates `path` (and its parent directories), refusing to replace an
/// existing file, and writes `contents` to it.
fn write_new(path: &Path, contents: &str) -> io::Result<()> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| OpenOptions::new().write(true).create_new(true).open(path))
        .and_then(|mut file| file.write_all(contents.as_bytes()))
}
