//! Loading the `data/` catalogues at run time.
//!
//! Catalogues are never compiled in, so tuning needs no rebuild. The record
//! stores a fingerprint of the files it was generated from, since the same
//! seed with different data gives a different family.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::error::EngineError;
use crate::grammar::catalogue::GrammarData;
use crate::grammar::functions::FunctionData;
use crate::history::catalogue::{GrammarChangeData, LexicalChangeData, SoundChangeData};
use crate::lexicon::catalogue::LexiconData;
use crate::lexicon::formation::FormationData;
use crate::lexicon::numerals::NumeralData;
use crate::phonology::allophony::AllophonyData;
use crate::phonology::catalogue::PhonologyData;
use crate::phonology::orthography::RomanizationData;
use crate::rng::fnv1a64;
use crate::scholarship::catalogue::ScholarshipData;
use crate::sentence::catalogue::SentenceData;
use crate::tree::FamilyData;
use crate::world::catalogue::WorldData;
use crate::writing::catalogue::WritingData;

/// Every catalogue the engine reads.
#[derive(Clone, Debug)]
pub struct Catalogue {
    pub phonology: PhonologyData,
    pub allophony: AllophonyData,
    pub lexicon: LexiconData,
    pub grammar: GrammarData,
    pub functions: FunctionData,
    pub romanization: RomanizationData,
    pub sound_changes: SoundChangeData,
    pub family: FamilyData,
    pub lexical_change: LexicalChangeData,
    pub grammar_change: GrammarChangeData,
    pub sentences: SentenceData,
    pub writing: WritingData,
    pub world: WorldData,
    pub scholarship: ScholarshipData,
    pub formation: FormationData,
    pub numerals: NumeralData,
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

/// A data file as read.
struct Source {
    path: PathBuf,
    text: String,
}

impl Source {
    fn parse<T: DeserializeOwned>(&self) -> Result<T, EngineError> {
        self.check(toml::from_str(&self.text).map_err(|e| e.to_string()))
    }

    /// Names the file in the error, if there is one.
    fn check<T>(&self, result: Result<T, String>) -> Result<T, EngineError> {
        result.map_err(|message| EngineError::Data {
            path: self.path.clone(),
            message,
        })
    }
}

/// Reads the data files, taking their fingerprint on the way.
struct Reader<'a> {
    dir: &'a Path,
    /// The names and contents so far, each ended by a zero byte.
    all: Vec<u8>,
}

impl Reader<'_> {
    fn read(&mut self, name: &str) -> Result<Source, EngineError> {
        let path = self.dir.join(name);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text.replace("\r\n", "\n"),
            Err(source) => return Err(EngineError::Io { path, source }),
        };
        for part in [name, &text] {
            self.all.extend_from_slice(part.as_bytes());
            self.all.push(0);
        }
        Ok(Source { path, text })
    }
}

impl Catalogue {
    /// Loads and validates every catalogue in `dir`.
    pub fn load(dir: &Path) -> Result<Self, EngineError> {
        let mut files = Reader {
            dir,
            all: Vec::new(),
        };
        // The fingerprint depends on this order.
        let phonology = files.read("phonology.toml")?;
        let allophony = files.read("allophony.toml")?;
        let concepts = files.read("concepts.toml")?;
        let colexification = files.read("colexification.toml")?;
        let grammar = files.read("grammar.toml")?;
        let romanization = files.read("romanization.toml")?;
        let sound_changes = files.read("sound_changes.toml")?;
        let family = files.read("family.toml")?;
        let lexical_change = files.read("lexical_change.toml")?;
        let grammar_change = files.read("grammar_change.toml")?;
        let sentences = files.read("sentences.toml")?;
        let writing = files.read("writing.toml")?;
        let world = files.read("world.toml")?;
        let scholarship = files.read("scholarship.toml")?;
        let formation = files.read("word_formation.toml")?;
        let numerals = files.read("numerals.toml")?;
        let functions = files.read("functions.toml")?;

        let lexicon = LexiconData::from_parts(concepts.parse()?, colexification.parse()?);
        let cat = Self {
            phonology: phonology.parse()?,
            allophony: allophony.parse()?,
            lexicon: concepts.check(lexicon)?,
            grammar: grammar.parse()?,
            functions: functions.parse()?,
            romanization: romanization.parse()?,
            sound_changes: sound_changes.parse()?,
            family: family.parse()?,
            lexical_change: lexical_change.parse()?,
            grammar_change: grammar_change.parse()?,
            sentences: sentences.check(sentences.parse::<SentenceData>()?.expand())?,
            writing: writing.parse()?,
            world: world.parse()?,
            scholarship: scholarship.parse()?,
            formation: formation.parse()?,
            numerals: numerals.parse()?,
            fingerprint: format!("{:016x}", fnv1a64(&files.all)),
        };
        // What the types cannot check.
        sound_changes.check(cat.sound_changes.validate())?;
        lexical_change.check(cat.lexical_change.validate(&cat.lexicon))?;
        family.check(cat.family.validate(&cat.lexicon))?;
        grammar.check(cat.grammar.validate(&cat.lexicon))?;
        functions.check(cat.functions.validate(&cat.lexicon))?;
        grammar_change.check(cat.grammar_change.validate())?;
        sentences.check(cat.sentences.validate(&cat.lexicon))?;
        writing.check(cat.writing.validate())?;
        world.check(cat.world.validate(&cat.lexicon))?;
        scholarship.check(cat.scholarship.validate())?;
        formation.check(cat.formation.validate(&cat.lexicon))?;
        numerals.check(cat.numerals.validate(&cat.lexicon))?;
        Ok(cat)
    }

    /// Loads the repository's own catalogues.
    pub fn load_default() -> Result<Self, EngineError> {
        Self::load(&repo_data_dir())
    }

    /// The same, read once for all the tests: that takes 30 ms, and some ask
    /// for it hundreds of times.
    #[cfg(test)]
    pub fn loaded() -> &'static Self {
        static ONCE: std::sync::LazyLock<Catalogue> =
            std::sync::LazyLock::new(|| Catalogue::load_default().expect("data loads"));
        &ONCE
    }
}
