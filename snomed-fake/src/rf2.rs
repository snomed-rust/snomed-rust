//! RF2 text for a generated release, and writing it to disk (spec/15
//! rules 3 and 7).

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use snomed_core::components::{Concept, Description, Relationship};
use snomed_core::time::EffectiveTime;
use snomed_rf2::record::Rf2Record;
use snomed_rf2::refset::{LanguageRefsetMember, OwlExpressionRefsetMember, SimpleRefsetMember};
use snomed_rf2::release_type::ReleaseType;

use crate::error::FakeError;
use crate::generate::FakeRelease;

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

impl FakeRelease {
    /// The Snapshot view's files in a fixed order, each with its RF2 path
    /// laid out as International Edition releases are.
    ///
    /// ```
    /// use snomed_fake::{generate, FakeOptions};
    ///
    /// let release = generate(&FakeOptions::default()).unwrap();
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
        self.files_of(ReleaseType::Snapshot)
    }

    /// The files of one release view (spec/02): the latest version of every
    /// row (Snapshot), every version (Full), or the rows of the latest
    /// release version alone (Delta).
    ///
    /// ```
    /// use snomed_fake::{generate, FakeOptions};
    /// use snomed_rf2::release_type::ReleaseType;
    ///
    /// let mut options = FakeOptions::default();
    /// options.releases = 3;
    /// let release = generate(&options).unwrap();
    /// let full = release.files_of(ReleaseType::Full);
    /// assert_eq!(full[0].path, "Full/Terminology/sct2_Concept_Full_INT_20270801.txt");
    /// assert!(full[0].contents.len() > release.files()[0].contents.len());
    /// ```
    pub fn files_of(&self, view: ReleaseType) -> Vec<ReleaseFile> {
        let date = self.effective_time;
        let mut concepts = header::<Concept>();
        for row in self.rows(view, &self.superseded.concepts, &self.concepts, |r| {
            r.effective_time
        }) {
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
        for row in self.rows(
            view,
            &self.superseded.descriptions,
            &self.descriptions,
            |r| r.effective_time,
        ) {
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
        for row in self.rows(
            view,
            &self.superseded.relationships,
            &self.relationships,
            |r| r.effective_time,
        ) {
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
        for row in self.rows(view, &self.superseded.owl_members, &self.owl_members, |r| {
            r.core.effective_time
        }) {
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
        for row in self.rows(view, &[], &self.language_members, |r| r.core.effective_time) {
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
        for row in self.rows(
            view,
            &self.superseded.simple_members,
            &self.simple_members,
            |r| r.core.effective_time,
        ) {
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
        let name = match view {
            ReleaseType::Full => "Full",
            ReleaseType::Snapshot => "Snapshot",
            ReleaseType::Delta => "Delta",
        };
        [
            ("Terminology/sct2_Concept_", "", concepts),
            ("Terminology/sct2_Description_", "-en", descriptions),
            ("Terminology/sct2_Relationship_", "", relationships),
            ("Terminology/sct2_sRefset_OWLExpression", "", owl),
            ("Refset/Language/der2_cRefset_Language", "-en", language),
            ("Refset/Content/der2_Refset_Simple", "", simple),
        ]
        .into_iter()
        .map(|(stem, language, contents)| ReleaseFile {
            path: format!("{name}/{stem}{name}{language}_INT_{date}.txt"),
            contents,
        })
        .collect()
    }

    /// The rows of one view, from the current rows and the replaced ones.
    fn rows<'a, T>(
        &self,
        view: ReleaseType,
        superseded: &'a [T],
        current: &'a [T],
        effective_time: impl Fn(&T) -> EffectiveTime + 'a,
    ) -> impl Iterator<Item = &'a T> + 'a {
        let latest = self.effective_time;
        let earlier = match view {
            ReleaseType::Full => superseded,
            _ => &[],
        };
        earlier.iter().chain(
            current
                .iter()
                .filter(move |row| view != ReleaseType::Delta || effective_time(row) == latest),
        )
    }

    /// Writes [`FakeRelease::files`], the Snapshot view, under `dir`, creating directories as
    /// needed, and returns the paths written.
    ///
    /// # Errors
    ///
    /// [`FakeError::Io`] naming the first file that could not be written.
    /// A file that already exists is never overwritten, and nothing is written
    /// beside another release's files (spec/15 rule 7). Files written before
    /// a later failure are left in place.
    ///
    /// ```
    /// use std::io::ErrorKind;
    /// use snomed_fake::{generate, FakeError, FakeOptions};
    ///
    /// let dir = std::env::temp_dir().join(format!("snomed-fake-write-{}", std::process::id()));
    /// # let _ = std::fs::remove_dir_all(&dir);
    /// let release = generate(&FakeOptions::default()).unwrap();
    /// let paths = release.write_snapshot(&dir).unwrap();
    /// assert!(paths.iter().all(|p| p.is_file()));
    ///
    /// // A second write into the same directory refuses to overwrite.
    /// match release.write_snapshot(&dir) {
    ///     Err(FakeError::Io { source, .. }) => assert_eq!(source.kind(), ErrorKind::AlreadyExists),
    ///     other => panic!("{other:?}"),
    /// }
    /// # std::fs::remove_dir_all(&dir).unwrap();
    /// ```
    pub fn write_snapshot(&self, dir: &Path) -> Result<Vec<PathBuf>, FakeError> {
        self.write_view(dir, ReleaseType::Snapshot)
    }

    /// Writes one view's [`FakeRelease::files_of`] under `dir`, as
    /// [`FakeRelease::write_snapshot`] does for the Snapshot view.
    ///
    /// # Errors
    ///
    /// [`FakeError::Io`], as for [`FakeRelease::write_snapshot`].
    pub fn write_view(&self, dir: &Path, view: ReleaseType) -> Result<Vec<PathBuf>, FakeError> {
        self.write_views(dir, &[view])
    }

    /// Writes the requested views, checking the entire tree for any of
    /// them before creating the first file (spec/15 rule 7). Repeated
    /// views are written once. Later I/O failures can leave earlier files.
    pub fn write_views(
        &self,
        dir: &Path,
        views: &[ReleaseType],
    ) -> Result<Vec<PathBuf>, FakeError> {
        let directory_error = |source| FakeError::Io {
            path: dir.to_path_buf(),
            source,
        };
        fs::create_dir_all(dir).map_err(directory_error)?;
        let existing = snomed_store::list_all_release_files(dir)
            .map_err(|error| directory_error(io::Error::other(error)))?;
        if let Some((path, _)) = existing
            .into_iter()
            .find(|(_, file)| views.contains(&file.release_type))
        {
            return Err(FakeError::Io {
                path,
                source: io::ErrorKind::AlreadyExists.into(),
            });
        }
        let mut written = Vec::new();
        let mut seen = Vec::new();
        for &view in views {
            if seen.contains(&view) {
                continue;
            }
            seen.push(view);
            for file in self.files_of(view) {
                let path = dir.join(file.path);
                write_new(&path, &file.contents).map_err(|source| FakeError::Io {
                    path: path.clone(),
                    source,
                })?;
                written.push(path);
            }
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
