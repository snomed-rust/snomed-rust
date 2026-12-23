//! RF2 release file name parsing, per `spec/03-file-naming.md`.
//!
//! ```
//! use snomed_rf2::filename::ReleaseFileName;
//! use snomed_rf2::release_type::ReleaseType;
//!
//! let f = ReleaseFileName::parse("der2_cRefset_LanguageDelta-en_INT_20190731.txt").unwrap();
//! assert_eq!(f.summary, "Language");
//! assert_eq!(f.release_type, ReleaseType::Delta);
//! assert_eq!(f.language_code.as_deref(), Some("en"));
//! ```

use std::fmt;

use snomed_core::time::EffectiveTime;

use crate::release_type::ReleaseType;

/// The FileType element of a release file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileType {
    /// `sct2` — core terminology component file.
    Sct2,
    /// `der2` — derivative (reference set) file.
    Der2,
}

impl FileType {
    pub const fn as_str(self) -> &'static str {
        match self {
            FileType::Sct2 => "sct2",
            FileType::Der2 => "der2",
        }
    }
}

/// Which reference set member type a release file holds, decided from its name
/// ([`ReleaseFileName::refset_kind`], spec/08). One variant per type in
/// [`crate::refset`]. Exhaustive on purpose (spec/rust-api-stability.md): a
/// new kind must fail the build of every loader until it is handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefsetKind {
    Simple,
    Language,
    Association,
    AttributeValue,
    SimpleMap,
    ExtendedMap,
    OwlExpression,
    ModuleDependency,
    RefsetDescriptor,
    DescriptionType,
    MrcmDomain,
    MrcmAttributeDomain,
    MrcmAttributeRange,
    MrcmModuleScope,
    OrderedComponent,
    OrderedAssociation,
    ComponentAnnotation,
    MemberAnnotation,
}

/// Errors from parsing a release file name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileNameError {
    /// Not a `.txt` file.
    Extension,
    /// Not five underscore-separated elements.
    Structure,
    /// A required naming element or a subtag in the language suffix is empty
    /// (spec/03 rules 1 and 3).
    EmptyElement(&'static str),
    /// Unrecognized FileType element.
    FileType(String),
    /// ContentSubType does not end in Full/Snapshot/Delta.
    ReleaseType(String),
    /// VersionDate is not a valid YYYYMMDD date.
    VersionDate(String),
}

impl fmt::Display for FileNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileNameError::Extension => write!(f, "release file name must end in .txt"),
            FileNameError::Structure => {
                write!(
                    f,
                    "release file name must have 5 underscore-separated elements"
                )
            }
            FileNameError::FileType(s) => write!(f, "unrecognized file type `{s}`"),
            FileNameError::EmptyElement(element) => {
                write!(f, "empty {element} in release file name")
            }
            FileNameError::ReleaseType(s) => {
                write!(
                    f,
                    "content subtype `{s}` does not end in Full, Snapshot, or Delta"
                )
            }
            FileNameError::VersionDate(s) => write!(f, "invalid version date `{s}`"),
        }
    }
}

impl std::error::Error for FileNameError {}

/// A parsed RF2 release file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseFileName {
    pub file_type: FileType,
    /// The ContentType element, e.g. `Concept`, `cRefset`, `iisssccRefset`.
    pub content_type: String,
    /// The summary prefix of ContentSubType, e.g. `Language`; empty for
    /// plain component files.
    pub summary: String,
    pub release_type: ReleaseType,
    /// Language code suffix of ContentSubType, e.g. `en` or `en-GB`.
    pub language_code: Option<String>,
    /// The CountryNamespace element, e.g. `INT`, `US1000124`.
    pub country_namespace: String,
    /// The VersionDate element.
    pub version_date: EffectiveTime,
}

impl ReleaseFileName {
    /// Parses a file name (base name only, no directory).
    pub fn parse(name: &str) -> Result<Self, FileNameError> {
        let stem = name.strip_suffix(".txt").ok_or(FileNameError::Extension)?;
        let parts: Vec<&str> = stem.split('_').collect();
        let [file_type, content_type, content_sub_type, country_namespace, version_date] =
            parts.as_slice()
        else {
            return Err(FileNameError::Structure);
        };

        let file_type = match *file_type {
            "sct2" => FileType::Sct2,
            "der2" => FileType::Der2,
            other => return Err(FileNameError::FileType(other.to_string())),
        };
        if content_type.is_empty() {
            return Err(FileNameError::EmptyElement("ContentType"));
        }
        if country_namespace.is_empty() {
            return Err(FileNameError::EmptyElement("CountryNamespace"));
        }

        // ContentSubType = [Summary]ReleaseType[-LanguageCode]
        let (head, language_code) = match content_sub_type.split_once('-') {
            Some((_, lang)) if lang.split('-').any(str::is_empty) => {
                return Err(FileNameError::EmptyElement("language subtag"));
            }
            Some((head, lang)) => (head, Some(lang.to_string())),
            None => (*content_sub_type, None),
        };
        let (summary, release_type) = ReleaseType::split_suffix(head)
            .ok_or_else(|| FileNameError::ReleaseType(content_sub_type.to_string()))?;

        let version_date = EffectiveTime::parse(version_date)
            .map_err(|_| FileNameError::VersionDate(version_date.to_string()))?;

        Ok(ReleaseFileName {
            file_type,
            content_type: content_type.to_string(),
            summary: summary.to_string(),
            release_type,
            language_code,
            country_namespace: country_namespace.to_string(),
            version_date,
        })
    }

    /// The reference set member type this file holds, or `None` when the name
    /// matches no type this workspace reads (spec/08, "Recognizing a refset
    /// file by name"). Editions append a tag to the summary, so most types
    /// match by prefix.
    ///
    /// ```
    /// use snomed_rf2::filename::{RefsetKind, ReleaseFileName};
    ///
    /// let name = "der2_cRefset_LanguageUKPCSnapshot-en_1000230_20251211.txt";
    /// let file = ReleaseFileName::parse(name).unwrap();
    /// assert_eq!(file.refset_kind(), Some(RefsetKind::Language));
    /// ```
    pub fn refset_kind(&self) -> Option<RefsetKind> {
        let summary = self.summary.as_str();
        let by_prefix: &[(&str, RefsetKind)] = match self.content_type.as_str() {
            "Refset" => return Some(RefsetKind::Simple),
            "iisssccRefset" => return Some(RefsetKind::ExtendedMap),
            "cRefset" => &[
                ("Language", RefsetKind::Language),
                ("MRCMModuleScope", RefsetKind::MrcmModuleScope),
            ],
            "sRefset" => &[
                ("SimpleMap", RefsetKind::SimpleMap),
                ("OWLExpression", RefsetKind::OwlExpression),
            ],
            "ssRefset" => &[("ModuleDependency", RefsetKind::ModuleDependency)],
            "cciRefset" => &[("RefsetDescriptor", RefsetKind::RefsetDescriptor)],
            "ciRefset" => &[
                ("DescriptionType", RefsetKind::DescriptionType),
                ("OrderedAssociation", RefsetKind::OrderedAssociation),
            ],
            "sssssssRefset" => &[("MRCMDomain", RefsetKind::MrcmDomain)],
            "cissccRefset" => &[("MRCMAttributeDomain", RefsetKind::MrcmAttributeDomain)],
            "ssccRefset" => &[("MRCMAttributeRange", RefsetKind::MrcmAttributeRange)],
            "iRefset" => &[("OrderedComponent", RefsetKind::OrderedComponent)],
            "scsRefset" => &[(
                "ComponentAnnotationStringValue",
                RefsetKind::ComponentAnnotation,
            )],
            "sscsRefset" => &[("MemberAnnotationStringValue", RefsetKind::MemberAnnotation)],
            _ => return None,
        };
        let prefixed = by_prefix
            .iter()
            .find(|(prefix, _)| summary.starts_with(prefix))
            .map(|&(_, kind)| kind);
        // Releases name these two variously ("HistoricalAssociation"), so
        // they match anywhere in the summary.
        prefixed.or(match self.content_type.as_str() {
            "cRefset" if summary.contains("Association") => Some(RefsetKind::Association),
            "cRefset" if summary.contains("AttributeValue") => Some(RefsetKind::AttributeValue),
            _ => None,
        })
    }

    /// Reconstructs the canonical base name without its `.txt` extension.
    /// This is suitable for derived artifacts such as NDJSON exports and
    /// preserves every parsed naming element (spec/03 rule 1).
    pub fn file_stem(&self) -> String {
        let language = self
            .language_code
            .as_deref()
            .map_or_else(String::new, |code| format!("-{code}"));
        format!(
            "{}_{}_{}{}{}_{}_{}",
            self.file_type.as_str(),
            self.content_type,
            self.summary,
            self.release_type,
            language,
            self.country_namespace,
            self.version_date
        )
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_concept_full() {
        let f = ReleaseFileName::parse("sct2_Concept_Full_INT_20190731.txt").unwrap();
        assert_eq!(f.file_type, FileType::Sct2);
        assert_eq!(f.content_type, "Concept");
        assert_eq!(f.summary, "");
        assert_eq!(f.release_type, ReleaseType::Full);
        assert_eq!(f.language_code, None);
        assert_eq!(f.country_namespace, "INT");
        assert_eq!(f.version_date.as_u32(), 20190731);
        assert_eq!(f.file_stem(), "sct2_Concept_Full_INT_20190731");
    }

    #[test]
    fn parses_description_snapshot_with_language() {
        let f = ReleaseFileName::parse("sct2_Description_Snapshot-en_INT_20190731.txt").unwrap();
        assert_eq!(f.content_type, "Description");
        assert_eq!(f.release_type, ReleaseType::Snapshot);
        assert_eq!(f.language_code.as_deref(), Some("en"));
        assert_eq!(f.file_stem(), "sct2_Description_Snapshot-en_INT_20190731");
    }

    #[test]
    fn parses_extended_map_refset() {
        let f = ReleaseFileName::parse("der2_iisssccRefset_ExtendedMapSnapshot_INT_20190731.txt")
            .unwrap();
        assert_eq!(f.file_type, FileType::Der2);
        assert_eq!(f.content_type, "iisssccRefset");
        assert_eq!(f.summary, "ExtendedMap");
        assert_eq!(f.release_type, ReleaseType::Snapshot);
    }

    #[test]
    fn parses_regional_language_code() {
        let f =
            ReleaseFileName::parse("der2_cRefset_LanguageSnapshot-en-GB_GB1000000_20190401.txt")
                .unwrap();
        assert_eq!(f.summary, "Language");
        assert_eq!(f.language_code.as_deref(), Some("en-GB"));
        assert_eq!(f.country_namespace, "GB1000000");
    }

    #[test]
    fn rejects_empty_naming_elements_and_language_subtags() {
        for (name, element) in [
            ("sct2__Snapshot_INT_20190731.txt", "ContentType"),
            ("sct2_Concept_Snapshot__20190731.txt", "CountryNamespace"),
            (
                "sct2_Description_Snapshot-_INT_20190731.txt",
                "language subtag",
            ),
            (
                "sct2_Description_Snapshot--en_INT_20190731.txt",
                "language subtag",
            ),
            (
                "sct2_Description_Snapshot-en-_INT_20190731.txt",
                "language subtag",
            ),
            (
                "sct2_Description_Snapshot-en--GB_INT_20190731.txt",
                "language subtag",
            ),
        ] {
            let error = ReleaseFileName::parse(name).unwrap_err();
            assert_eq!(error, FileNameError::EmptyElement(element));
            assert!(error.to_string().contains(element), "{name}: {error}");
        }
    }

    #[test]
    fn rejects_malformed_names() {
        assert_eq!(
            ReleaseFileName::parse("sct2_Concept_Full_INT_20190731.csv"),
            Err(FileNameError::Extension)
        );
        assert_eq!(
            ReleaseFileName::parse("sct2_Concept_Full_20190731.txt"),
            Err(FileNameError::Structure)
        );
        assert_eq!(
            ReleaseFileName::parse("xxx2_Concept_Full_INT_20190731.txt"),
            Err(FileNameError::FileType("xxx2".to_string()))
        );
        assert_eq!(
            ReleaseFileName::parse("sct2_Concept_Fully_INT_20190731.txt"),
            Err(FileNameError::ReleaseType("Fully".to_string()))
        );
        assert_eq!(
            ReleaseFileName::parse("sct2_Concept_Full_INT_2019073.txt"),
            Err(FileNameError::VersionDate("2019073".to_string()))
        );
        assert_eq!(
            ReleaseFileName::parse("sct2_Concept_Full_INT_20230229.txt"),
            Err(FileNameError::VersionDate("20230229".to_string()))
        );
    }

    #[test]
    fn recognizes_every_refset_kind_with_and_without_an_edition_tag() {
        for (pattern, summary, kind) in [
            ("Refset", "Simple", RefsetKind::Simple),
            ("cRefset", "Language", RefsetKind::Language),
            ("cRefset", "Association", RefsetKind::Association),
            ("cRefset", "AttributeValue", RefsetKind::AttributeValue),
            ("sRefset", "SimpleMap", RefsetKind::SimpleMap),
            ("iisssccRefset", "ExtendedMap", RefsetKind::ExtendedMap),
            ("sRefset", "OWLExpression", RefsetKind::OwlExpression),
            ("ssRefset", "ModuleDependency", RefsetKind::ModuleDependency),
            (
                "cciRefset",
                "RefsetDescriptor",
                RefsetKind::RefsetDescriptor,
            ),
            ("ciRefset", "DescriptionType", RefsetKind::DescriptionType),
            ("sssssssRefset", "MRCMDomain", RefsetKind::MrcmDomain),
            (
                "cissccRefset",
                "MRCMAttributeDomain",
                RefsetKind::MrcmAttributeDomain,
            ),
            (
                "ssccRefset",
                "MRCMAttributeRange",
                RefsetKind::MrcmAttributeRange,
            ),
            ("cRefset", "MRCMModuleScope", RefsetKind::MrcmModuleScope),
            ("iRefset", "OrderedComponent", RefsetKind::OrderedComponent),
            (
                "ciRefset",
                "OrderedAssociation",
                RefsetKind::OrderedAssociation,
            ),
            (
                "scsRefset",
                "ComponentAnnotationStringValue",
                RefsetKind::ComponentAnnotation,
            ),
            (
                "sscsRefset",
                "MemberAnnotationStringValue",
                RefsetKind::MemberAnnotation,
            ),
        ] {
            for tag in ["", "UKPC", "UKCL"] {
                let name = format!("der2_{pattern}_{summary}{tag}Snapshot_1000230_20251211.txt");
                let file = ReleaseFileName::parse(&name).unwrap();
                assert_eq!(file.refset_kind(), Some(kind), "{name}");
            }
        }
    }

    #[test]
    fn leaves_unknown_refset_names_unrecognized() {
        for name in [
            "sct2_Concept_Snapshot_INT_20190731.txt",
            "der2_cRefset_OrderedComponentSnapshot_INT_20190731.txt",
            "der2_cRefset_UKLanguageSnapshot_INT_20190731.txt",
            "der2_sRefset_OWLOntologySnapshot_INT_20190731.txt",
            "der2_sRefset_AssociationSnapshot_INT_20190731.txt",
            "der2_iisssciRefset_ExtendedMapSnapshot_INT_20190731.txt",
        ] {
            let file = ReleaseFileName::parse(name).unwrap();
            assert_eq!(file.refset_kind(), None, "{name}");
        }
    }

    #[test]
    fn file_types_and_errors_have_stable_human_readable_text() {
        assert_eq!(FileType::Sct2.as_str(), "sct2");
        assert_eq!(FileType::Der2.as_str(), "der2");

        for error in [
            FileNameError::Extension,
            FileNameError::Structure,
            FileNameError::FileType("bad".to_string()),
            FileNameError::ReleaseType("bad".to_string()),
            FileNameError::VersionDate("bad".to_string()),
        ] {
            assert!(!error.to_string().is_empty());
        }
    }
}
