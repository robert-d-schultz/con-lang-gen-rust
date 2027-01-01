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
pub mod tone;
pub mod vowel_space;
pub mod word;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::rng::Stream;
use allophony::AllophonicRule;
use harmony::Harmony;
use inventory::Inventory;
use phonotactics::Phonotactics;
use prosody::Prosody;
use rule::Frame;
use vowel_space::{VowelAllophone, VowelMeasure};
use word::Word;

pub use segment::{
    Airstream, Articulator, Backness, Binary, Consonant, Height, Manner, Phonation, Place,
    Secondary, Segment, Sonority, Vowel,
};

/// A language's sound system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Phonology {
    pub inventory: Inventory,
    pub phonotactics: Phonotactics,
    pub prosody: Prosody,
    /// Vowel harmony, if every word shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harmony: Option<Harmony>,
    /// Ordered rules from phonemic to surface forms.
    pub allophony: Vec<AllophonicRule>,
    /// Mean place and spread of each oral vowel quality, as if measured.
    pub vowel_space: Vec<VowelMeasure>,
    /// Allophones that move a vowel on the chart, by rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vowel_allophones: Vec<VowelAllophone>,
}

impl Phonology {
    /// What a rule needs to know to apply to a whole word of this language.
    #[must_use]
    pub fn word_frame(&self) -> Frame<'_> {
        let long = self.inventory.all().any(segment::is_geminate);
        word_frame(&self.phonotactics, &self.prosody).with_long_consonants(long)
    }

    /// A word as it is pronounced.
    #[must_use]
    pub fn surface(&self, word: &Word) -> Word {
        allophony::surface(&self.allophony, &self.phonotactics, &self.prosody, word)
    }
}

/// A sound system before anyone has measured its vowels.
pub(crate) struct Sounds {
    pub inventory: Inventory,
    pub phonotactics: Phonotactics,
    pub prosody: Prosody,
    pub harmony: Option<Harmony>,
    pub allophony: Vec<AllophonicRule>,
}

impl Sounds {
    /// Measures the vowels, as the language's words have them.
    pub(crate) fn measured(
        self,
        data: &catalogue::VowelSpaceData,
        words: &[&Word],
        rng: &mut Stream,
    ) -> Phonology {
        let Self {
            inventory,
            phonotactics,
            prosody,
            harmony,
            allophony,
        } = self;
        let vowel_space = vowel_space::generate(data, &inventory, rng);
        let frame = word_frame(&phonotactics, &prosody);
        let changes = allophony::vowel_changes(&allophony, words, frame);
        let vowel_allophones = vowel_space::allophones(data, &vowel_space, &changes);
        Phonology {
            inventory,
            phonotactics,
            prosody,
            harmony,
            allophony,
            vowel_space,
            vowel_allophones,
        }
    }
}

/// The frame in which a rule applies to a whole word of a language with
/// these syllables and this stress.
#[must_use]
pub fn word_frame<'a>(phonotactics: &'a Phonotactics, prosody: &Prosody) -> Frame<'a> {
    Frame::word(&phonotactics.onset_clusters).with_rhythm(prosody.secondary)
}
