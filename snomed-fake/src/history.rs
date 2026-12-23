//! Later release versions on top of the first one (spec/15 rule 9).
//!
//! Each later version changes the current rows in place and keeps the row it
//! replaced in [`Superseded`], so the current rows are always the Snapshot
//! view and both together are the Full view.

use std::collections::HashSet;

use snomed_core::components::{Concept, Description, Relationship};
use snomed_core::constants;
use snomed_core::sctid::SctId;
use snomed_core::time::EffectiveTime;
use snomed_rf2::refset::{OwlExpressionRefsetMember, SimpleRefsetMember};

use crate::generate::FakeRelease;
use crate::rng::Rng;

/// Percentage of the concepts nothing else refers to that each later version
/// inactivates.
const INACTIVATE_CONCEPT_PERCENT: u8 = 5;
/// Percentage of the remaining active simple refset members each later
/// version inactivates.
const INACTIVATE_MEMBER_PERCENT: u8 = 5;
/// Percentage of active concepts' synonyms whose case significance each later
/// version changes.
const CHANGE_DESCRIPTION_PERCENT: u8 = 2;
/// Separates the history's random stream from the first version's, so that
/// asking for more versions does not change the first.
const HISTORY_STREAM: u64 = 0x5851_F42D_4C95_7F2D;

/// The row versions a later release version replaced, oldest first. Empty for
/// a release of one version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Superseded {
    /// Earlier concept versions.
    pub concepts: Vec<Concept>,
    /// Earlier description versions.
    pub descriptions: Vec<Description>,
    /// Earlier relationship versions.
    pub relationships: Vec<Relationship>,
    /// Earlier OWL axiom refset member versions.
    pub owl_members: Vec<OwlExpressionRefsetMember>,
    /// Earlier simple refset member versions.
    pub simple_members: Vec<SimpleRefsetMember>,
}

/// Applies one later version per date in `dates`, in order. `candidates` are
/// the concepts that may be inactivated; nothing may refer to any of them.
/// Those also in `twins` stay active whatever is drawn for them.
pub(crate) fn evolve(
    release: &mut FakeRelease,
    seed: u64,
    candidates: &[SctId],
    twins: &HashSet<SctId>,
    dates: &[EffectiveTime],
) {
    let mut rng = Rng::new(seed ^ HISTORY_STREAM);
    let mut remaining = candidates.to_vec();
    let mut inactive: HashSet<SctId> = HashSet::new();
    for &date in dates {
        let mut leaving: HashSet<SctId> = remaining
            .iter()
            .copied()
            .filter(|_| rng.chance(INACTIVATE_CONCEPT_PERCENT))
            .collect();
        remaining.retain(|id| !leaving.contains(id));
        leaving.retain(|id| !twins.contains(id));
        inactive.extend(&leaving);

        for row in &mut release.concepts {
            if leaving.contains(&row.id) {
                release.superseded.concepts.push(row.clone());
                row.active = false;
                row.effective_time = date;
            }
        }
        for row in &mut release.relationships {
            if row.active && leaving.contains(&row.source_id) {
                release.superseded.relationships.push(row.clone());
                row.active = false;
                row.effective_time = date;
            }
        }
        for row in &mut release.owl_members {
            if leaving.contains(&row.core.referenced_component_id) {
                release.superseded.owl_members.push(row.clone());
                row.core.active = false;
                row.core.effective_time = date;
            }
        }
        for row in &mut release.simple_members {
            let concept_left = leaving.contains(&row.core.referenced_component_id);
            if row.core.active && (concept_left || rng.chance(INACTIVATE_MEMBER_PERCENT)) {
                release.superseded.simple_members.push(row.clone());
                row.core.active = false;
                row.core.effective_time = date;
            }
        }
        for row in &mut release.descriptions {
            if row.type_id == constants::SYNONYM
                && !inactive.contains(&row.concept_id)
                && rng.chance(CHANGE_DESCRIPTION_PERCENT)
            {
                release.superseded.descriptions.push(row.clone());
                row.case_significance_id =
                    if row.case_significance_id == constants::CASE_INSENSITIVE {
                        constants::CASE_SENSITIVE
                    } else {
                        constants::CASE_INSENSITIVE
                    };
                row.effective_time = date;
            }
        }
        release.effective_time = date;
    }
}

/// `date` moved `years` later (29 February becomes the 28th), or `None` past
/// the year 9999.
pub(crate) fn years_later(date: EffectiveTime, years: u32) -> Option<EffectiveTime> {
    let year = date.year().checked_add(years).filter(|&y| y <= 9999)?;
    let month = date.month();
    let day = if month == 2 && date.day() == 29 {
        28
    } else {
        date.day()
    };
    EffectiveTime::parse(&format!("{year:04}{month:02}{day:02}")).ok()
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years_later_moves_only_leap_days() {
        let later = |date: &str, years| {
            years_later(EffectiveTime::parse(date).unwrap(), years).map(|d| d.as_u32())
        };
        assert_eq!(later("20240229", 1), Some(20_250_228));
        assert_eq!(later("20240215", 1), Some(20_250_215));
        assert_eq!(later("20240829", 1), Some(20_250_829));
        assert_eq!(later("99980801", 1), Some(99_990_801));
        assert_eq!(later("99990801", 1), None);
    }
}
