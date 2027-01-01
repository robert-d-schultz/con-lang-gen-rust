//! The view of example sentences: glossed words, what the examples show of
//! how a language marks things, and syntax trees as `forest` source.

use std::collections::BTreeMap;

use conlang_engine::grammar::construction::{Construction, Pattern};
use conlang_engine::grammar::terms::{Category, Host};
use conlang_engine::record::Language;
use conlang_engine::sentence::{PhraseLabel, Sentence, Token, Tree, WordClass};
use conlang_engine::writing::Script;
use serde::Serialize;

use crate::tex;

#[derive(Debug, Serialize)]
pub struct MorphView {
    pub form: String,
    pub gloss: String,
    /// Whether the gloss is an abbreviation.
    pub grammatical: bool,
}

#[derive(Debug, Serialize)]
pub struct WordView {
    pub spelling: String,
    /// The word in the language's script.
    pub native: Option<String>,
    pub morphs: Vec<MorphView>,
}

#[derive(Debug, Serialize)]
pub struct SentenceView {
    /// The language whose font has the native words, by node id. `None` if
    /// they are not to be shown.
    pub font: Option<String>,
    pub words: Vec<WordView>,
    pub translation: String,
    /// The literal translation, where it says something else.
    pub literal: Option<String>,
}

/// A syntax tree, chosen because the order of its words hides its structure.
#[derive(Debug, Serialize)]
pub struct TreeView {
    /// What it shows: `verb`, `question` or `relative`.
    pub kind: &'static str,
    pub translation: String,
    /// The tree in `forest`'s bracket notation, ready for LaTeX.
    pub forest: String,
}

/// How a language marks what its examples show, as keys for the template.
#[derive(Debug, Serialize)]
pub struct MarkingView {
    /// Whether case marks each of these, going by the examples.
    pub place_by_case: bool,
    pub instrument_by_case: bool,
    /// The name of the case, if one marks recipients.
    pub recipient_case: Option<&'static str>,
    /// Whether it is in the accusative, as the thing given is.
    pub recipient_as_object: bool,
    /// Whether `give' has the recipient for its only object, and whether the
    /// recipient is an object beside the other.
    pub recipient_alone: bool,
    pub two_objects: bool,
    pub possessor_by_case: bool,
    /// Whether the noun possessed shows that it has a possessor.
    pub possessor_on_noun: bool,
    /// Whether the second of two joined clauses leaves out a subject that
    /// is the first one's too.
    pub shared_subject_dropped: bool,
    /// The glosses of the words behind the relativizer and complementizer.
    pub relativizer: Option<String>,
    pub complementizer: Option<String>,
    /// Whether the complementizer ends its clause.
    pub complementizer_last: bool,
    /// Whether conjunctions end their clauses, which then come first.
    pub conjunction_last: bool,
    /// Whether the verb of a command shows some value, as of tense or person.
    pub command_inflected: bool,
    /// Whether the subject of 'want' is in the ergative.
    pub wanting_with_ergative: bool,
}

/// The words of a sentence in the script, each with what stands after it, in
/// the order in which its signs are set. `closes` says whether the sentence
/// ends a text.
fn native_words(s: &Sentence, script: &Script, closes: bool) -> Vec<Option<String>> {
    let written: Vec<String> = s.words.iter().filter_map(|w| w.written.clone()).collect();
    let mut set = script.punctuate(&written, true, closes).into_iter();
    s.words
        .iter()
        .map(|w| {
            w.written.as_ref()?;
            Some(script.as_set(set.next()?.trim_end()))
        })
        .collect()
}

/// The view of a sentence. `native` is the script of a language whose native
/// text is shown, with its node id.
#[must_use]
pub fn sentence(s: &Sentence, native: Option<(&str, &Script)>, closes: bool) -> SentenceView {
    let written = match native {
        Some((_, script)) => native_words(s, script, closes),
        None => vec![None; s.words.len()],
    };
    let words = s.words.iter().zip(written).map(|(w, native)| WordView {
        spelling: w.spelling.clone(),
        native,
        morphs: w
            .morphs
            .iter()
            .map(|m| MorphView {
                form: m.form.to_string(),
                gloss: m.gloss.clone(),
                grammatical: m.grammatical,
            })
            .collect(),
    });
    SentenceView {
        font: native.map(|(font, _)| font.to_owned()),
        words: words.collect(),
        translation: s.translation.clone(),
        literal: s.literal.clone(),
    }
}

/// How a sentence is built, whatever its words are: the class of each word
/// in order, and what its affixes mark. Agreement is left to the paradigms:
/// it differs from noun to noun, and wears away without the sentence being
/// built otherwise.
fn shape(lang: &Language, s: &Sentence) -> Vec<(WordClass, Vec<String>)> {
    fn classes(tree: &Tree, out: &mut Vec<WordClass>) {
        match tree {
            Tree::Phrase { children, .. } => children.iter().for_each(|c| classes(c, out)),
            Tree::Moved { tree, .. } => classes(tree, out),
            Tree::Word { class, .. } => out.push(*class),
            Tree::Trace { .. } | Tree::Dropped | Tree::Gap => {}
        }
    }
    let morphology = &lang.grammar.morphology;
    let agreeing = [
        Category::Gender,
        Category::VerbGender,
        Category::Agreement,
        Category::ObjectAgreement,
    ];
    let agreeing: Vec<&str> = (agreeing.into_iter())
        .filter_map(|c| morphology.system(c))
        .flat_map(|s| s.values.iter().flat_map(|g| g.0.split('.')))
        .collect();
    let mut kinds = Vec::new();
    classes(&s.tree, &mut kinds);
    let marks = |w: &Token| -> Vec<String> {
        let affixes = w.morphs.iter().filter(|m| m.grammatical);
        let marks = affixes.flat_map(|m| m.gloss.split('.'));
        let marks = marks.filter(|g| !agreeing.contains(g));
        marks.map(str::to_owned).collect()
    };
    kinds.into_iter().zip(s.words.iter().map(marks)).collect()
}

/// The examples by id. A language that builds one as the language it is
/// `compared` with does is spared it, all but the first two, which show its
/// words.
#[must_use]
pub fn examples(
    lang: &Language,
    compared: Option<&Language>,
    native: Option<(&str, &Script)>,
) -> BTreeMap<String, SentenceView> {
    let new = |s: &&Sentence| {
        let other = compared.and_then(|c| Some((c, find(c, &s.id)?)));
        ["intransitive", "transitive"].contains(&s.id.as_str())
            || other.is_none_or(|(c, theirs)| shape(c, theirs) != shape(lang, s))
    };
    let all = lang.sentences.examples.iter().filter(new);
    all.map(|s| (s.id.clone(), sentence(s, native, false)))
        .collect()
}

fn find<'a>(lang: &'a Language, id: &str) -> Option<&'a Sentence> {
    lang.sentences.examples.iter().find(|s| s.id == id)
}

/// Whether a node of the tree passes.
fn any(tree: &Tree, pass: &dyn Fn(&Tree) -> bool) -> bool {
    pass(tree)
        || match tree {
            Tree::Phrase { children, .. } => children.iter().any(|c| any(c, pass)),
            Tree::Moved { tree, .. } => any(tree, pass),
            Tree::Word { .. } | Tree::Trace { .. } | Tree::Dropped | Tree::Gap => false,
        }
}

#[must_use]
pub fn marking(lang: &Language) -> MarkingView {
    let shows = |id: &str, grams: &[&str]| {
        find(lang, id).is_some_and(|s| {
            let morphs = s.words.iter().flat_map(|w| &w.morphs);
            morphs
                .filter(|m| m.grammatical)
                .any(|m| m.gloss.split('.').any(|g| grams.contains(&g)))
        })
    };
    let in_tree =
        |id: &str, pass: &dyn Fn(&Tree) -> bool| find(lang, id).is_some_and(|s| any(&s.tree, pass));
    let introduced_last = |t: &Tree| {
        matches!(t, Tree::Phrase { label: PhraseLabel::Complementizer, children }
            if matches!(children.last(), Some(Tree::Word { class: WordClass::Complementizer, .. })))
    };
    let syntax = &lang.grammar.syntax;
    let gives = |p| syntax.pattern(Construction::Giving) == Some(p);
    MarkingView {
        place_by_case: shows("place", &["LOC"]),
        instrument_by_case: shows("instrument", &["INS", "COM"]),
        recipient_case: [("DAT", "dative"), ("ALL", "allative")]
            .into_iter()
            .find(|(gram, _)| shows("recipient", &[*gram]))
            .map(|(_, name)| name),
        recipient_as_object: find(lang, "recipient").is_some_and(|s| {
            let accusative = |w: &&Token| {
                let mut marks = w.morphs.iter().filter(|m| m.grammatical);
                marks.any(|m| m.gloss.split('.').any(|g| g == "ACC"))
            };
            s.words.iter().filter(accusative).count() > 1
        }),
        recipient_alone: gives(Pattern::RecipientAsObject),
        two_objects: gives(Pattern::TwoObjects),
        possessor_by_case: shows("genitive", &["GEN"]),
        possessor_on_noun: shows("genitive", &["POSS"]),
        shared_subject_dropped: in_tree("coordination", &|t| *t == Tree::Dropped),
        relativizer: syntax.relativizer.as_ref().map(|c| c.0.clone()),
        complementizer: syntax.complementizer.as_ref().map(|c| c.0.clone()),
        complementizer_last: in_tree("complement", &introduced_last),
        conjunction_last: in_tree("cause", &introduced_last),
        command_inflected: find(lang, "command").is_some_and(|s| {
            let systems = lang.grammar.morphology.host_categories(Host::Verb);
            let values: Vec<&str> = systems
                .iter()
                .flat_map(|s| s.values.iter().map(|g| g.0.as_str()))
                .collect();
            let mut morphs = s.words.iter().flat_map(|w| &w.morphs);
            morphs.any(|m| {
                let mut marks = m.gloss.split(['.', '\\']);
                m.grammatical && marks.any(|g| values.contains(&g))
            })
        }),
        wanting_with_ergative: shows("wanting", &["ERG"]),
    }
}

/// Which trees a language could show, best first within each kind.
#[must_use]
pub fn tree(lang: &Language, kind: &'static str) -> Option<TreeView> {
    let has_moved = |t: &Tree, class: WordClass| {
        any(
            t,
            &|t| matches!(t, Tree::Moved { tree, .. } if any(tree, &|w| matches!(w, Tree::Word { class: c, .. } if *c == class))),
        )
    };
    let s = match kind {
        "verb" => find(lang, "transitive").filter(|s| has_moved(&s.tree, WordClass::Verb)),
        "question" => {
            find(lang, "object_question").filter(|s| has_moved(&s.tree, WordClass::Pronoun))
        }
        _ => find(lang, "relative_object"),
    }?;
    Some(TreeView {
        kind,
        translation: s.translation.trim_end_matches('.').to_owned(),
        forest: forest(&s.tree, &s.words, None),
    })
}

const fn phrase_label(l: PhraseLabel) -> &'static str {
    match l {
        PhraseLabel::Sentence => "S",
        PhraseLabel::Complementizer => "CP",
        PhraseLabel::Verb => "VP",
        PhraseLabel::VerbGroup => "V′",
        PhraseLabel::Noun => "NP",
        PhraseLabel::Adposition => "PP",
    }
}

const fn class_label(c: WordClass) -> &'static str {
    match c {
        WordClass::Noun => "N",
        WordClass::Pronoun => "Pron",
        WordClass::Verb => "V",
        WordClass::Adjective => "A",
        WordClass::Adposition => "P",
        WordClass::Conjunction => "Conj",
        WordClass::Complementizer => "C",
        WordClass::Particle => "Prt",
        WordClass::Determiner => "D",
        WordClass::Numeral => "Num",
        WordClass::Classifier => "Clf",
    }
}

/// The letter that ties a moved phrase to its trace.
fn letter(id: u8) -> char {
    char::from(b'i' + id.saturating_sub(1).min(17))
}

/// `moved` is the number of the movement that brought this phrase here.
fn forest(tree: &Tree, words: &[Token], moved: Option<u8>) -> String {
    let mark = moved.map_or_else(String::new, |id| {
        format!("\\textsubscript{{{}}}", letter(id))
    });
    match tree {
        Tree::Phrase { label, children } => {
            let inner: Vec<String> = children.iter().map(|c| forest(c, words, None)).collect();
            format!("[{{{}{mark}}} {}]", phrase_label(*label), inner.join(" "))
        }
        Tree::Word { class, index } => {
            let word = words.get(*index).map_or_else(String::new, |w| {
                let gloss: Vec<String> = w
                    .morphs
                    .iter()
                    .map(|m| {
                        let g = tex::escape(&m.gloss);
                        if m.grammatical {
                            format!("\\gl{{{g}}}")
                        } else {
                            g
                        }
                    })
                    .collect();
                let spelling = tex::escape(&w.spelling);
                format!("\\textit{{{spelling}}}\\\\{}", gloss.join("-"))
            });
            format!("[{{{}{mark}}} [{{{word}}}]]", class_label(*class))
        }
        Tree::Moved { id, tree } => forest(tree, words, Some(*id)),
        Tree::Trace { id } => format!("[{{t\\textsubscript{{{}}}}}]", letter(*id)),
        Tree::Dropped => "[{NP} [{\\textit{pro}}]]".to_owned(),
        Tree::Gap => "[{NP} [{Ø}]]".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_ties_what_moved_to_its_trace() {
        let word = |class, index| Tree::Word { class, index };
        let t = Tree::Phrase {
            label: PhraseLabel::Sentence,
            children: vec![
                Tree::Moved {
                    id: 1,
                    tree: Box::new(word(WordClass::Verb, 0)),
                },
                Tree::Phrase {
                    label: PhraseLabel::Verb,
                    children: vec![Tree::Trace { id: 1 }, Tree::Gap],
                },
            ],
        };
        let token = Token {
            word: "ka".parse().expect("parses"),
            spelling: "k_a".to_owned(),
            morphs: Vec::new(),
            lexeme: None,
            written: None,
        };
        assert_eq!(
            forest(&t, &[token], None),
            "[{S} [{V\\textsubscript{i}} [{\\textit{k\\_a}\\\\}]] [{VP} [{t\\textsubscript{i}}] [{NP} [{Ø}]]]]"
        );
    }
}
