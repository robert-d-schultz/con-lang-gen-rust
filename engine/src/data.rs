//! Loading the `data/` catalogues at run time.
//!
//! Catalogues are never compiled in, so tuning needs no rebuild. The record
//! stores a fingerprint of the files it was generated from, since the same
//! seed with different data gives a different family.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::error::EngineError;
use crate::grammar::catalogue::GrammarData;
use crate::history::catalogue::SoundChangeData;
use crate::history::grammatical::GrammarChangeData;
use crate::history::lexical::LexicalChangeData;
use crate::lexicon::catalogue::LexiconData;
use crate::phonology::allophony::AllophonyData;
use crate::phonology::catalogue::PhonologyData;
use crate::phonology::orthography::RomanizationData;
use crate::rng::fnv1a64;
use crate::sentence::catalogue::SentenceData;
use crate::tree::FamilyData;
use crate::world::catalogue::WorldData;
use crate::writing::catalogue::WritingData;

/// The data files, in fingerprint order.
pub const FILES: [&str; 13] = [
    "phonology.toml",
    "allophony.toml",
    "concepts.toml",
    "colexification.toml",
    "grammar.toml",
    "romanization.toml",
    "sound_changes.toml",
    "family.toml",
    "lexical_change.toml",
    "grammar_change.toml",
    "sentences.toml",
    "writing.toml",
    "world.toml",
];

/// Every catalogue the engine reads.
#[derive(Clone, Debug)]
pub struct Catalogue {
    pub phonology: PhonologyData,
    pub allophony: AllophonyData,
    pub lexicon: LexiconData,
    pub grammar: GrammarData,
    pub romanization: RomanizationData,
    pub sound_changes: SoundChangeData,
    pub family: FamilyData,
    pub lexical_change: LexicalChangeData,
    pub grammar_change: GrammarChangeData,
    pub sentences: SentenceData,
    pub writing: WritingData,
    pub world: WorldData,
    /// FNV-1a over the files' contents (line endings normalized), as hex.
    pub fingerprint: String,
}

/// The repository's own `data/` directory.
#[must_use]
pub fn repo_data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("data")
}

fn read(dir: &Path, name: &str) -> Result<String, EngineError> {
    let path = dir.join(name);
    std::fs::read_to_string(&path)
        .map(|s| s.replace("\r\n", "\n"))
        .map_err(|source| EngineError::Io { path, source })
}

fn parse<T: DeserializeOwned>(dir: &Path, name: &str, text: &str) -> Result<T, EngineError> {
    toml::from_str(text).map_err(|e| EngineError::Data {
        path: dir.join(name),
        message: e.to_string(),
    })
}

impl Catalogue {
    /// Loads and validates every catalogue in `dir`.
    pub fn load(dir: &Path) -> Result<Self, EngineError> {
        let mut all = Vec::new();
        let mut read_one = |name: &str| -> Result<String, EngineError> {
            let text = read(dir, name)?;
            all.extend_from_slice(name.as_bytes());
            all.push(0);
            all.extend_from_slice(text.as_bytes());
            all.push(0);
            Ok(text)
        };
        let [
            phonology,
            allophony,
            concepts,
            colexification,
            grammar,
            romanization,
            sound_changes,
            family,
            lexical_change,
            grammar_change,
            sentences,
            writing,
            world,
        ] = FILES;
        let phonology = read_one(phonology)?;
        let allophony = read_one(allophony)?;
        let concepts = read_one(concepts)?;
        let colexification = read_one(colexification)?;
        let grammar = read_one(grammar)?;
        let romanization = read_one(romanization)?;
        let sound_changes = read_one(sound_changes)?;
        let family = read_one(family)?;
        let lexical_change = read_one(lexical_change)?;
        let grammar_change = read_one(grammar_change)?;
        let sentences = read_one(sentences)?;
        let writing = read_one(writing)?;
        let world = read_one(world)?;

        let lexicon = LexiconData::from_parts(
            parse(dir, FILES[2], &concepts)?,
            parse(dir, FILES[3], &colexification)?,
        )
        .map_err(|message| EngineError::Data {
            path: dir.join(FILES[2]),
            message,
        })?;
        let sound_changes: SoundChangeData = parse(dir, FILES[6], &sound_changes)?;
        sound_changes
            .validate()
            .map_err(|message| EngineError::Data {
                path: dir.join(FILES[6]),
                message,
            })?;
        let family: FamilyData = parse(dir, FILES[7], &family)?;
        family.validate().map_err(|message| EngineError::Data {
            path: dir.join(FILES[7]),
            message,
        })?;
        let grammar_change: GrammarChangeData = parse(dir, FILES[9], &grammar_change)?;
        grammar_change
            .validate()
            .map_err(|message| EngineError::Data {
                path: dir.join(FILES[9]),
                message,
            })?;
        let sentences: SentenceData = parse(dir, FILES[10], &sentences)?;
        sentences
            .validate(&lexicon)
            .map_err(|message| EngineError::Data {
                path: dir.join(FILES[10]),
                message,
            })?;
        let writing: WritingData = parse(dir, FILES[11], &writing)?;
        writing.validate().map_err(|message| EngineError::Data {
            path: dir.join(FILES[11]),
            message,
        })?;
        let world: WorldData = parse(dir, FILES[12], &world)?;
        world
            .validate(&lexicon)
            .map_err(|message| EngineError::Data {
                path: dir.join(FILES[12]),
                message,
            })?;
        Ok(Self {
            phonology: parse(dir, FILES[0], &phonology)?,
            allophony: parse(dir, FILES[1], &allophony)?,
            lexicon,
            grammar: parse(dir, FILES[4], &grammar)?,
            romanization: parse(dir, FILES[5], &romanization)?,
            sound_changes,
            family,
            lexical_change: parse(dir, FILES[8], &lexical_change)?,
            grammar_change,
            sentences,
            writing,
            world,
            fingerprint: format!("{:016x}", fnv1a64(&all)),
        })
    }

    /// Loads the repository's own catalogues.
    pub fn load_default() -> Result<Self, EngineError> {
        Self::load(&repo_data_dir())
    }
}
