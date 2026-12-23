//! Phonology: segments, IPA, syllables and words, rules, inventories,
//! phonotactics, prosody, allophony and romanization.

pub mod allophony;
pub mod catalogue;
pub mod inventory;
pub mod ipa;
pub mod orthography;
pub mod phonotactics;
pub mod prosody;
pub mod rule;
pub mod segment;
pub mod statistics;
pub mod vowel_space;
pub mod word;

pub use segment::{
    Airstream, Articulator, Backness, Binary, Consonant, Height, Manner, Phonation, Place,
    Secondary, Segment, Sonority, Vowel,
};
