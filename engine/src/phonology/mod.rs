//! Phonology: segments, IPA, syllables and words, rules, inventories,
//! phonotactics, prosody, allophony and romanization.

pub mod allophony;
pub mod catalogue;
pub mod harmony;
pub mod inventory;
pub mod ipa;
pub mod orthography;
pub mod phonotactics;
pub mod prosody;
pub mod rule;
pub mod segment;
pub mod statistics;
pub mod tone;
pub mod vowel_space;
pub mod word;

pub use segment::{
    Airstream, Articulator, Backness, Binary, Consonant, Height, Manner, Phonation, Place,
    Secondary, Segment, Sonority, Vowel,
};

/// The frame in which a rule applies to a whole word of a language with
/// these syllables and this stress.
#[must_use]
pub fn word_frame<'a>(
    phonotactics: &'a phonotactics::Phonotactics,
    prosody: &prosody::Prosody,
) -> rule::Frame<'a> {
    rule::Frame::word(&phonotactics.onset_clusters).with_rhythm(prosody.secondary)
}
