//! The view of word formation: the affixes and compounds of a language, and
//! the built words that no longer show how they were made.

use conlang_engine::history::{FormationChange, History};
use conlang_engine::lexicon::catalogue::AffixUse;
use conlang_engine::lexicon::formation::{Affix, Built, Parts};
use conlang_engine::lexicon::{Lexeme, LexemeId};
use conlang_engine::phonology::catalogue::Side;
use conlang_engine::phonology::word::Morph;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::shared::gloss_of;

/// How many examples an affix or the compounds get.
const MAX_EXAMPLES: usize = 2;
/// How many compounds are shown.
const MAX_COMPOUNDS: usize = 4;
/// How many words that hide their making are listed.
const MAX_OBSCURED: usize = 6;

/// A word with its meaning.
#[derive(Debug, Serialize)]
pub struct WordView {
    pub form: String,
    pub gloss: String,
}

/// A built word and the words it is made of.
#[derive(Debug, Serialize)]
pub struct BuiltView {
    pub word: WordView,
    pub parts: Vec<WordView>,
}

#[derive(Debug, Serialize)]
pub struct AffixView {
    pub form: String,
    /// Its shape in words of the second set, where there is harmony.
    pub second: Option<String>,
    pub prefix: bool,
    /// What it makes, as a phrase.
    pub makes: &'static str,
    pub count: usize,
    pub examples: Vec<BuiltView>,
}

/// A built word that no longer looks it.
#[derive(Debug, Serialize)]
pub struct ObscuredView {
    pub word: WordView,
    /// What it was once made of, in the words of whoever made it.
    pub made_of: String,
    /// What the same parts would give now.
    pub remade: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FormationView {
    pub affixes: Vec<AffixView>,
    pub compounds: usize,
    pub head_last: bool,
    pub compound_examples: Vec<BuiltView>,
    /// How many of the language's words are derived.
    pub derived: usize,
    /// How many built words no longer show their making.
    pub hidden: usize,
    pub obscured: Vec<ObscuredView>,
    /// The parent's affixes that make no more words here.
    pub lost: Vec<LostView>,
    /// The affixes that grew out of words.
    pub arisen: Vec<ArisenView>,
    /// Whether the head of new compounds changed sides.
    pub turned: bool,
}

/// An affix that makes no more words.
#[derive(Debug, Serialize)]
pub struct LostView {
    /// The parent's form.
    pub form: String,
    pub makes: &'static str,
    /// Whether the sound laws left nothing of it.
    pub worn: bool,
    /// How many words it made are still in use.
    pub count: usize,
}

/// An affix that was a word.
#[derive(Debug, Serialize)]
pub struct ArisenView {
    pub form: String,
    pub makes: &'static str,
    pub word: WordView,
    /// A compound that shows the way.
    pub shown_by: Option<WordView>,
}

/// What an affix makes.
const fn makes(by: AffixUse) -> &'static str {
    match by {
        AffixUse::Agent => "nouns for one who does it",
        AffixUse::Instrument => "nouns for what it is done with",
        AffixUse::Place => "nouns for where it is",
        AffixUse::Action => "nouns for the doing and what comes of it",
        AffixUse::Quality => "nouns for a quality",
        AffixUse::Diminutive => "nouns for a small or young one",
        AffixUse::Causative => "verbs for bringing it about",
        AffixUse::Having => "adjectives for having it",
        AffixUse::Lacking => "adjectives for lacking it",
    }
}

/// The parts of a built word in English: "hunt" + agent.
pub fn made_of(built: &Built, gloss: &dyn Fn(LexemeId) -> String) -> String {
    match built.parts {
        Parts::Derived { base, by } => format!("`{}' + {}", gloss(base), by.name()),
        Parts::Compound { first, second, .. } => {
            format!("`{}' + `{}'", gloss(first), gloss(second))
        }
    }
}

/// The language whose words a built word was made of.
pub fn maker_of<'a>(record: &'a FamilyRecord, built: &Built) -> Option<&'a Language> {
    record.root.find(&built.with).map(|n| &n.language)
}

fn word(record: &FamilyRecord, lang: &Language, l: &Lexeme) -> WordView {
    WordView {
        form: l.form.to_string(),
        gloss: gloss_of(record, lang, l.id),
    }
}

/// Reads off how the language makes words.
pub fn build(
    record: &FamilyRecord,
    lang: &Language,
    parent: Option<(&Language, &History)>,
) -> FormationView {
    let f = &lang.formation;
    let hidden = |id: LexemeId| f.obscured.iter().any(|o| o.lexeme == id);
    let built = || {
        let all = lang.lexicon.lexemes.iter();
        all.filter_map(|l| Some((l, l.built.as_ref()?)))
    };
    let view = |l: &Lexeme, parts: &[LexemeId]| {
        let parts = parts.iter();
        let parts = parts.map(|p| Some(word(record, lang, lang.lexicon.get(*p)?)));
        Some(BuiltView {
            word: word(record, lang, l),
            parts: parts.collect::<Option<_>>()?,
        })
    };
    let affix = |a: &Affix| {
        let with = built().filter_map(|(l, b)| match b.parts {
            Parts::Derived { base, by } if by == a.by => Some((l, base)),
            _ => None,
        });
        let with: Vec<_> = with.collect();
        let dash = |form: &str| {
            if a.suffix {
                format!("-{form}")
            } else {
                format!("{form}-")
            }
        };
        let first = a.form.to_string();
        let harmony = lang.phonology.harmony.as_ref();
        let second = harmony.map(|h| Morph(h.shifted(&a.form.0, Side::Second)).to_string());
        AffixView {
            second: second.filter(|s| *s != first).map(|s| dash(&s)),
            form: dash(&first),
            prefix: !a.suffix,
            makes: makes(a.by),
            count: with.len(),
            examples: with
                .iter()
                .filter(|(l, _)| !hidden(l.id))
                .filter_map(|(l, base)| view(l, &[*base]))
                .take(MAX_EXAMPLES)
                .collect(),
        }
    };
    let obscured = f.obscured.iter().filter_map(|o| {
        let l = lang.lexicon.get(o.lexeme)?;
        let b = l.built.as_ref()?;
        let maker = maker_of(record, b)?;
        Some(ObscuredView {
            word: word(record, lang, l),
            made_of: made_of(b, &|id| gloss_of(record, maker, id)),
            remade: o.remade.as_ref().map(ToString::to_string),
        })
    });
    let affixed = |form: &Morph, suffix: bool| {
        if suffix {
            format!("-{form}")
        } else {
            format!("{form}-")
        }
    };
    let changes = parent.map_or(&[][..], |(_, h)| h.formation_changes.as_slice());
    let lost = changes.iter().filter_map(|c| {
        let FormationChange::AffixLost { by, form } = c else {
            return None;
        };
        let was = parent?.0.formation.affix(*by)?;
        let made = |b: &Built| matches!(b.parts, Parts::Derived { by: x, .. } if x == *by);
        Some(LostView {
            form: affixed(&was.form, was.suffix),
            makes: makes(*by),
            worn: form.0.is_empty(),
            count: built().filter(|(_, b)| made(b)).count(),
        })
    });
    let arisen = changes.iter().filter_map(|c| {
        let FormationChange::AffixArose {
            affix,
            word: old,
            shown_by,
        } = c
        else {
            return None;
        };
        let shown = shown_by.iter().find(|id| !hidden(**id));
        Some(ArisenView {
            form: affixed(&affix.form, affix.suffix),
            makes: makes(affix.by),
            word: WordView {
                form: old.to_string(),
                gloss: gloss_of(record, lang, affix.source?),
            },
            shown_by: shown
                .and_then(|id| lang.lexicon.get(*id))
                .map(|l| word(record, lang, l)),
        })
    });
    let turned = changes
        .iter()
        .any(|c| matches!(c, FormationChange::CompoundsTurned { .. }));
    let derived = |b: &Built| matches!(b.parts, Parts::Derived { .. });
    FormationView {
        affixes: f.affixes.iter().map(affix).collect(),
        compounds: built().filter(|(_, b)| !derived(b)).count(),
        head_last: f.head_last,
        compound_examples: built()
            .filter(|(l, _)| !hidden(l.id))
            .filter_map(|(l, b)| match b.parts {
                Parts::Compound { first, second, .. } => view(l, &[first, second]),
                Parts::Derived { .. } => None,
            })
            .take(MAX_COMPOUNDS)
            .collect(),
        derived: built().filter(|(_, b)| derived(b)).count(),
        hidden: f.obscured.len(),
        obscured: obscured.take(MAX_OBSCURED).collect(),
        lost: lost.collect(),
        arisen: arisen.collect(),
        turned,
    }
}
