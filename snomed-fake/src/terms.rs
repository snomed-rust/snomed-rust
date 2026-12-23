//! Fictional terms (spec/15 rule 2): every word is built here, from these
//! lists, and none is taken from a SNOMED CT release.

use crate::rng::Rng;

/// Semantic tags for the top-level hierarchies, assigned in turn; a
/// generated concept takes its parent's tag (spec/15 rule 8).
pub(crate) const TAGS: [&str; 8] = [
    "finding",
    "disorder",
    "procedure",
    "body structure",
    "substance",
    "organism",
    "qualifier value",
    "observable entity",
];

const ADJECTIVES: [&str; 16] = [
    "Acute",
    "Chronic",
    "Lateral",
    "Medial",
    "Minor",
    "Major",
    "Upper",
    "Lower",
    "Primary",
    "Secondary",
    "Partial",
    "Complete",
    "Early",
    "Late",
    "Central",
    "Peripheral",
];

const ONSETS: [&str; 16] = [
    "b", "c", "d", "f", "g", "k", "l", "m", "n", "p", "r", "s", "t", "v", "z", "th",
];

const VOWELS: [&str; 5] = ["a", "e", "i", "o", "u"];

/// A made-up word, unique per `serial`: one syllable per hexadecimal digit
/// of `serial`, least significant first and at least three, its onset chosen
/// by the digit and its vowel at random. The onsets contain no vowels, so
/// the onset sequence (and with it `serial`) can be read back from the word,
/// and two serials never share a word.
pub(crate) fn stem(rng: &mut Rng, serial: u64) -> String {
    let mut word = String::new();
    let mut syllable = |rest: &mut u64| {
        let [low, ..] = rest.to_le_bytes();
        #[expect(
            clippy::indexing_slicing,
            reason = "RCA-EXC-2: the mask keeps the index below 16, the length of ONSETS"
        )]
        word.push_str(ONSETS[usize::from(low & 0x0F)]);
        word.push_str(rng.pick(&VOWELS).unwrap_or("a"));
        *rest >>= 4_i32;
    };
    let mut rest = serial;
    // Three syllables always, so even the first serials read as words;
    // then one more per remaining digit.
    for _ in 0_i32..3_i32 {
        syllable(&mut rest);
    }
    while rest != 0 {
        syllable(&mut rest);
    }
    word
}

/// A clinical-looking term: a random adjective and a unique stem.
pub(crate) fn clinical(rng: &mut Rng, serial: u64) -> String {
    let adjective = rng.pick(&ADJECTIVES).unwrap_or("Minor");
    let stem = stem(rng, serial);
    format!("{adjective} {stem}")
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn stems_are_unique_per_serial() {
        let mut rng = Rng::new(5);
        let words: HashSet<String> = (0..5000).map(|n| stem(&mut rng, n)).collect();
        assert_eq!(words.len(), 5000);
        assert!(stem(&mut rng, 0).starts_with('b'));
        assert_eq!(stem(&mut rng, 0).len(), 6);
        assert!(stem(&mut rng, 0x1000).len() > 6);
        assert!(stem(&mut rng, u64::MAX).starts_with("th"));
    }

    #[test]
    fn clinical_terms_start_with_an_adjective() {
        let mut rng = Rng::new(6);
        let term = clinical(&mut rng, 17);
        let (adjective, _) = term.split_once(' ').unwrap();
        assert!(ADJECTIVES.contains(&adjective), "{term}");
    }
}
