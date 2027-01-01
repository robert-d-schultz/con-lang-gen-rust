//! The view of word formation: the affixes and compounds of a language, and
//! the built words that no longer show how they were made.

use std::collections::BTreeSet;

use conlang_engine::grammar::terms::INCLUSIVE;
use conlang_engine::history::{FormationChange, History};
use conlang_engine::lexicon::catalogue::AffixUse;
use conlang_engine::lexicon::formation::{Affix, Built, Parts};
use conlang_engine::lexicon::{Lexeme, LexemeId};
use conlang_engine::phonology::catalogue::Side;
use conlang_engine::phonology::word::Morph;
use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use serde::Serialize;

use crate::shared::{WordView, gloss_of, line_to};

/// How many examples an affix or the compounds get.
const MAX_EXAMPLES: usize = 2;
/// How many compounds are shown.
const MAX_COMPOUNDS: usize = 4;
/// How many with the head on the other side are shown beside them.
const MAX_OLDER: usize = 2;
/// How many words that hide their making are listed.
const MAX_OBSCURED: usize = 6;

/// A word that another is made of.
#[derive(Debug, Serialize)]
pub struct PartView {
    pub word: WordView,
    /// What it meant when the other was made of it, where that is not what
    /// it means now, and the language that it meant it in.
    pub then: Option<(String, String)>,
}

/// A built word and the words it is made of.
#[derive(Debug, Serialize)]
pub struct BuiltView {
    pub word: WordView,
    pub parts: Vec<PartView>,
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
    /// The word that it was, if it became an affix on the branch from the
    /// parent.
    pub arisen: Option<ArisenView>,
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
    /// Whether the head of a new compound comes last.
    pub head_last: bool,
    /// Compounds with their head where a new one has it.
    pub compound_examples: Vec<BuiltView>,
    /// Compounds made when the head had its place on the other side.
    pub older_compounds: Vec<BuiltView>,
    /// How many of the language's words are derived.
    pub derived: usize,
    /// How many built words no longer show their making.
    pub hidden: usize,
    pub obscured: Vec<ObscuredView>,
    /// The parent's affixes that make no more words here.
    pub lost: Vec<LostView>,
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

/// The word that became an affix.
#[derive(Debug, Serialize)]
pub struct ArisenView {
    pub word: WordView,
    /// A compound that shows the way.
    pub shown_by: Option<WordView>,
    /// Whether it was a verb beside another, and no head of compounds.
    pub was_verb: bool,
}

/// What an affix makes, as linguists call it.
const fn makes(by: AffixUse) -> &'static str {
    match by {
        AffixUse::Agent => "agent nouns",
        AffixUse::Instrument => "names of instruments",
        AffixUse::Place => "names of places",
        AffixUse::Action => "nouns of action or its result",
        AffixUse::Quality => "abstract nouns of quality",
        AffixUse::Diminutive => "diminutives",
        AffixUse::Causative => "causative verbs",
        AffixUse::Having => "adjectives meaning `having'",
        AffixUse::Lacking => "adjectives meaning `without'",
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

/// Whether a derived word has the affix that now makes words of its kind,
/// and not one that has given way to it since the word was made.
fn has_present_affix(record: &FamilyRecord, node: &LanguageNode, built: &Built) -> bool {
    let Parts::Derived { by, .. } = built.parts else {
        return false;
    };
    let renewed = |h: &History| {
        let arose = |c: &FormationChange| matches!(c, FormationChange::AffixArose { affix, .. } if affix.by == by);
        h.formation_changes.iter().any(arose)
    };
    // The word was made with the affixes of the language it was made in, and
    // every branch from there to here may have renewed them.
    let since = line_to(&record.root, &node.id).into_iter().rev();
    !since
        .take_while(|n| n.id != built.with)
        .any(|n| n.history.as_ref().is_some_and(renewed))
}

/// The words that show best how words are made, at most `most`: rather those
/// whose parts still mean what they did, and rather none with a part that
/// another shows already.
fn telling(mut words: Vec<BuiltView>, most: usize) -> Vec<BuiltView> {
    // An affix that merged with its stem shows nothing.
    words.retain(|v| v.parts.iter().all(|p| p.word.form != v.word.form));
    let as_then = |v: &BuiltView| v.parts.iter().all(|p| p.then.is_none());
    let (plain, moved): (Vec<_>, Vec<_>) = words.into_iter().partition(as_then);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let fresh = |v: &BuiltView| {
        let parts: Vec<String> = v.parts.iter().map(|p| p.word.form.clone()).collect();
        let fresh = parts.iter().all(|p| !seen.contains(p));
        if fresh {
            seen.extend(parts);
        }
        fresh
    };
    let (fresh, rest): (Vec<_>, Vec<_>) = plain.into_iter().chain(moved).partition(fresh);
    fresh.into_iter().chain(rest).take(most).collect()
}

/// The compounds with a head, which stands on one side: 'you and I' has none.
fn headed<'a>(words: &[(&'a Lexeme, &'a Built)]) -> Vec<(&'a Lexeme, &'a Built)> {
    let mut words = words.to_vec();
    words.retain(|(l, _)| !l.concepts.iter().any(|c| c.0 == INCLUSIVE));
    words
}

/// Reads off how the language makes words.
pub fn build(
    record: &FamilyRecord,
    node: &LanguageNode,
    parent: Option<&Language>,
    name_of: &dyn Fn(&str) -> String,
) -> FormationView {
    let lang = &node.language;
    let parent = parent.zip(node.history.as_ref());
    let f = &lang.formation;
    // The numbers have a section of their own.
    let numbers: Vec<LexemeId> = lang.numerals.words.values().copied().collect();
    let hidden = |id: LexemeId| f.obscured.iter().any(|o| o.lexeme == id);
    let shown = |id: LexemeId| !hidden(id) && !numbers.contains(&id);
    let built = || {
        let all = lang.lexicon.lexemes.iter();
        all.filter_map(|l| Some((l, l.built.as_ref()?)))
    };
    let part = |built: &Built, id: LexemeId| {
        let word = WordView::of(record, lang, lang.lexicon.get(id)?);
        let maker = maker_of(record, built)?;
        let then = gloss_of(record, maker, id);
        let changed = !then.is_empty() && then != word.gloss;
        Some(PartView {
            word,
            then: changed.then(|| (then, name_of(&built.with))),
        })
    };
    let view = |l: &Lexeme, built: &Built| {
        let parts = built.parts.words().map(|p| part(built, p));
        Some(BuiltView {
            word: WordView::of(record, lang, l),
            parts: parts.collect::<Option<_>>()?,
        })
    };
    let chosen = |words: &[(&Lexeme, &Built)], most: usize| {
        let words = words.iter().filter(|(l, _)| shown(l.id));
        telling(words.filter_map(|(l, b)| view(l, b)).collect(), most)
    };
    let changes = parent.map_or(&[][..], |(_, h)| h.formation_changes.as_slice());
    let arisen = |by: AffixUse| {
        changes.iter().find_map(|c| match c {
            FormationChange::AffixArose {
                affix,
                word,
                shown_by,
            } if affix.by == by => {
                let shown = shown_by.iter().find(|id| shown(**id));
                let shown = shown.and_then(|id| lang.lexicon.get(*id));
                Some(ArisenView {
                    word: WordView {
                        form: word.to_string(),
                        gloss: gloss_of(record, lang, affix.source?),
                    },
                    shown_by: shown.map(|l| WordView::of(record, lang, l)),
                    was_verb: shown_by.is_empty(),
                })
            }
            _ => None,
        })
    };
    let affixed = |form: &str, suffix: bool| {
        if suffix {
            format!("-{form}")
        } else {
            format!("{form}-")
        }
    };
    let affix = |a: &Affix| {
        let with = |b: &Built| {
            let made = matches!(b.parts, Parts::Derived { by, .. } if by == a.by);
            made && has_present_affix(record, node, b)
        };
        let with: Vec<_> = built().filter(|(_, b)| with(b)).collect();
        let first = a.form.to_string();
        let harmony = lang.phonology.harmony.as_ref();
        let second = harmony.map(|h| Morph(h.shifted(&a.form.0, Side::Second)).to_string());
        AffixView {
            second: second
                .filter(|s| *s != first)
                .map(|s| affixed(&s, a.suffix)),
            form: affixed(&first, a.suffix),
            prefix: !a.suffix,
            makes: makes(a.by),
            count: with.len(),
            examples: chosen(&with, MAX_EXAMPLES),
            arisen: arisen(a.by),
        }
    };
    let obscured = f.obscured.iter().filter_map(|o| {
        let l = lang.lexicon.get(o.lexeme)?;
        if numbers.contains(&l.id) {
            return None;
        }
        let b = l.built.as_ref()?;
        let maker = maker_of(record, b)?;
        Some(ObscuredView {
            word: WordView::of(record, lang, l),
            made_of: made_of(b, &|id| gloss_of(record, maker, id)),
            remade: o.remade.as_ref().map(ToString::to_string),
        })
    });
    let lost = changes.iter().filter_map(|c| {
        let FormationChange::AffixLost { by, form } = c else {
            return None;
        };
        let was = parent?.0.formation.affix(*by)?;
        let made = |b: &Built| matches!(b.parts, Parts::Derived { by: x, .. } if x == *by);
        Some(LostView {
            form: affixed(&was.form.to_string(), was.suffix),
            makes: makes(*by),
            worn: form.0.is_empty(),
            count: built().filter(|(_, b)| made(b)).count(),
        })
    });
    let turned = changes
        .iter()
        .any(|c| matches!(c, FormationChange::CompoundsTurned { .. }));
    let derived = |b: &Built| matches!(b.parts, Parts::Derived { .. });
    let as_now = |b: &Built| matches!(b.parts, Parts::Compound { head_last, .. } if head_last == f.head_last);
    let compounds = built().filter(|(_, b)| !derived(b));
    let (new, old): (Vec<_>, Vec<_>) = compounds.partition(|(_, b)| as_now(b));
    FormationView {
        affixes: f.affixes.iter().map(affix).collect(),
        compounds: new.len() + old.len(),
        head_last: f.head_last,
        compound_examples: chosen(&headed(&new), MAX_COMPOUNDS),
        older_compounds: chosen(&headed(&old), MAX_OLDER),
        derived: built().filter(|(_, b)| derived(b)).count(),
        hidden: (f.obscured.iter())
            .filter(|o| !numbers.contains(&o.lexeme))
            .count(),
        obscured: obscured.take(MAX_OBSCURED).collect(),
        lost: lost.collect(),
        turned,
    }
}
