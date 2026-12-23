//! Generating a family from a seed.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Catalogue;
use crate::grammar::{self, Grammar};
use crate::history::{Alignments, Branch, Evolved, History, Stage};
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{self, Lexeme, Lexicon};
use crate::phonology::inventory::{self, Inventory};
use crate::phonology::phonotactics::{self, Phonotactics};
use crate::phonology::segment::Segment;
use crate::phonology::word::Word;
use crate::phonology::{allophony, orthography, prosody, vowel_space};
use crate::record::{ConceptInfo, FamilyRecord, Language, LanguageNode, Phonology, Rendering};
use crate::rng::{Seed, Stream};
use crate::sentence::{self, Sentences};
use crate::tree::{self, NamingData, Shape};

/// Every segment that occurs in the language's phonemic forms: lexemes,
/// affixes, paradigm cells and the question particle.
#[must_use]
pub fn occurring_segments(lexicon: &Lexicon, grammar: &Grammar) -> BTreeSet<Segment> {
    let mut set: BTreeSet<Segment> = lexicon
        .lexemes
        .iter()
        .flat_map(|l| l.form.segments())
        .collect();
    for e in &grammar.morphology.exponents {
        set.extend(e.form.0.iter().copied());
    }
    for p in &grammar.paradigms {
        for c in &p.cells {
            for w in &c.words {
                set.extend(w.segments());
            }
        }
    }
    if let Some(w) = &grammar.syntax.question_particle {
        set.extend(w.segments());
    }
    set
}

/// Restricts the inventory and phonotactics to the segments in use, so the
/// inventory is exactly the set of occurring segments (DESIGN.md
/// invariant).
fn prune(
    cat: &Catalogue,
    inventory: &Inventory,
    phonotactics: &mut Phonotactics,
    used: &BTreeSet<Segment>,
) -> Inventory {
    let pruned = Inventory::from_segments(inventory.all().filter(|s| used.contains(s)));
    phonotactics
        .onset_clusters
        .retain(|c| c.iter().all(|s| used.contains(s)));
    phonotactics
        .codas
        .retain(|c| c.iter().all(|s| used.contains(s)));
    // The repair segments must be phonemes too; if one never occurred, take
    // the next preference that did.
    if !pruned.contains(phonotactics.epenthetic_vowel)
        && let Some(v) = cat
            .phonology
            .syllables
            .epenthetic
            .iter()
            .copied()
            .chain(pruned.vowels.iter().copied())
            .find(|v| pruned.contains(*v))
    {
        phonotactics.epenthetic_vowel = v;
    }
    if !pruned.contains(phonotactics.onset_filler)
        && let Some(c) = pruned.consonants.first()
    {
        phonotactics.onset_filler = *c;
    }
    pruned
}

fn gloss(cat: &Catalogue, lexeme: &Lexeme) -> String {
    lexeme
        .concepts
        .first()
        .and_then(|c| cat.lexicon.concept(c))
        .map_or_else(|| "?".to_owned(), |c| c.short_gloss().to_owned())
}

/// Generates the proto-language.
fn proto_language(seed: Seed, cat: &Catalogue) -> Language {
    let stream = |name: &str| Stream::new(seed, &format!("proto/{name}"));
    let inventory = inventory::generate(&cat.phonology, &mut stream("phonology/inventory"));
    let mut phonotactics = phonotactics::generate(
        &cat.phonology,
        &inventory,
        &mut stream("phonology/phonotactics"),
    );
    let prosody = prosody::generate(&cat.phonology, &mut stream("phonology/prosody"));
    let maker = FormMaker {
        words: &cat.phonology.words,
        frequency: &cat.phonology.segment_frequency,
        inventory: &inventory,
        phonotactics: &phonotactics,
        prosody: &prosody,
    };
    let mut lexicon = lexicon::generate(&cat.lexicon, &maker, seed, "proto/lexicon");
    let gloss_of = |l: &Lexeme| gloss(cat, l);
    let mut grammar = grammar::generate(
        &cat.grammar,
        &lexicon,
        &gloss_of,
        &maker,
        &mut stream("grammar"),
        &mut stream("grammar/questions"),
    );
    grammar::draw_linkers(
        &cat.grammar,
        &mut grammar.syntax,
        &mut stream("grammar/linkers"),
    );
    if grammar.has_clusivity() {
        lexicon::add_clusivity(&cat.lexicon, &maker, seed, "proto/lexicon", &mut lexicon);
    }

    let used = occurring_segments(&lexicon, &grammar);
    let inventory = prune(cat, &inventory, &mut phonotactics, &used);

    let words: Vec<&Word> = lexicon.lexemes.iter().map(|l| &l.form).collect();
    let allophony = allophony::generate(
        cat,
        &inventory,
        &phonotactics,
        &words,
        &mut stream("phonology/allophony"),
    );
    let vowel_space = vowel_space::generate(
        &cat.phonology.vowel_space,
        &inventory,
        &mut stream("phonology/vowel-space"),
    );
    let vowel_allophones = vowel_space::allophones(
        &cat.phonology.vowel_space,
        &vowel_space,
        &allophony::vowel_changes(&allophony, &words, &phonotactics),
    );
    let orthography = orthography::generate(
        &cat.romanization,
        &inventory,
        !prosody.tones.is_empty(),
        &mut stream("orthography"),
    );

    let renderings = lexicon
        .lexemes
        .iter()
        .map(|l| {
            let surface = allophony::surface(&allophony, &phonotactics, &l.form);
            (
                l.id.0,
                Rendering {
                    spelling: orthography.spell(&l.form),
                    surface: (surface != l.form).then_some(surface),
                },
            )
        })
        .collect();

    Language {
        // Named once the whole family exists, so names stay distinct.
        name: String::new(),
        phonology: Phonology {
            inventory,
            phonotactics,
            prosody,
            allophony,
            vowel_space,
            vowel_allophones,
        },
        orthography,
        lexicon,
        renderings,
        grammar,
        // Composed once the whole family exists.
        sentences: Sentences::default(),
        writing: None,
    }
}

/// Roman numerals for telling apart languages that would share a name.
fn roman(n: usize) -> String {
    const NUMERALS: [&str; 9] = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    NUMERALS
        .get(n.wrapping_sub(2))
        .map_or_else(|| n.to_string(), |s| (*s).to_owned())
}

/// The Levenshtein distance between two strings, by character, ignoring
/// case.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().flat_map(char::to_lowercase).collect();
    let b: Vec<char> = b.chars().flat_map(char::to_lowercase).collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitute = diagonal + usize::from(ca != cb);
            diagonal = row[j + 1];
            row[j + 1] = substitute.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    row[b.len()]
}

/// A name for `lang` unlike every name in `taken`: its own word for the
/// first naming concept that gives one, or failing that the first such
/// word with a numeral.
fn name_for(naming: &NamingData, lang: &Language, taken: &BTreeSet<String>) -> String {
    let names: Vec<String> = naming
        .concepts
        .iter()
        .filter_map(|c| lang.lexicon.for_concept(c))
        .map(|l| lang.orthography.spell_name(&l.form))
        .collect();
    let unlike = |n: &String| {
        taken
            .iter()
            .all(|t| edit_distance(n, t) >= naming.min_distance)
    };
    if let Some(n) = names.iter().find(|n| unlike(n)) {
        return n.clone();
    }
    let base = names
        .first()
        .cloned()
        .unwrap_or_else(|| "Language".to_owned());
    (2..)
        .map(|k| format!("{base} {}", roman(k)))
        .find(|n| !taken.contains(n))
        .unwrap_or(base)
}

/// Names every language, parent before children, so that no two names
/// are alike.
fn name_languages(naming: &NamingData, node: &mut LanguageNode, taken: &mut BTreeSet<String>) {
    let name = name_for(naming, &node.language, taken);
    taken.insert(name.clone());
    node.language.name = name;
    for c in &mut node.children {
        name_languages(naming, c, taken);
    }
}

/// What growing the tree passes down a lineage, and gathers from it.
struct Growth<'a> {
    seed: Seed,
    cat: &'a Catalogue,
    /// The id the next new word gets.
    next_lexeme_id: u32,
    /// Each node's inherited words aligned with their etyma in its parent.
    alignments: BTreeMap<String, Alignments>,
    /// The forms of each branch's words at the ends of its epochs.
    stages: BTreeMap<String, Vec<Stage>>,
}

/// Evolves a language's daughters along the drawn tree, and theirs in turn,
/// parent before children. `used` holds the laws already applied on the
/// lineage above `shape`.
fn grow(
    g: &mut Growth<'_>,
    language: Language,
    shape: &Shape,
    history: Option<History>,
    used: &BTreeSet<String>,
) -> LanguageNode {
    let mut children = Vec::with_capacity(shape.children.len());
    for c in &shape.children {
        let branch = Branch {
            id: &c.id,
            start_bp: shape.date_bp,
            end_bp: c.date_bp,
            used,
            first_lexeme_id: g.next_lexeme_id,
        };
        let Evolved {
            language: daughter,
            history: h,
            alignments,
            stages,
        } = crate::history::evolve(g.seed, g.cat, &language, &branch);
        let newest = h.lexical_changes.iter().map(|c| c.new.0 + 1).max();
        g.next_lexeme_id = g.next_lexeme_id.max(newest.unwrap_or(0));
        g.alignments.insert(c.id.clone(), alignments);
        g.stages.insert(c.id.clone(), stages);
        let mut lineage = used.clone();
        lineage.extend(h.sound_changes.iter().map(|c| c.name.clone()));
        children.push(grow(g, daughter, c, Some(h), &lineage));
    }
    LanguageNode {
        id: shape.id.clone(),
        date_bp: shape.date_bp,
        language,
        history,
        children,
    }
}

/// Generates a whole family record from a seed.
#[must_use]
pub fn generate(seed: Seed, cat: &Catalogue) -> FamilyRecord {
    let shape = tree::draw(&cat.family.tree, &mut Stream::new(seed, "tree"));
    let proto = proto_language(seed, cat);
    let mut growth = Growth {
        seed,
        cat,
        next_lexeme_id: proto
            .lexicon
            .lexemes
            .iter()
            .map(|l| l.id.0 + 1)
            .max()
            .unwrap_or(0),
        alignments: BTreeMap::new(),
        stages: BTreeMap::new(),
    };
    let mut root = grow(&mut growth, proto, &shape, None, &BTreeSet::new());
    name_languages(&cat.family.naming, &mut root, &mut BTreeSet::new());
    let text_title = sentence::compose_family(seed, cat, &mut root);
    crate::writing::write_family(seed, cat, &mut root, &growth.stages);
    let analysis = crate::analysis::analyse(cat, &root, &growth.alignments);
    let proto = &root.language;
    let family_name = proto.name.clone();

    let mut concept_ids: BTreeSet<&ConceptId> = BTreeSet::new();
    let mut stack = vec![&root];
    while let Some(node) = stack.pop() {
        concept_ids.extend(
            node.language
                .lexicon
                .lexemes
                .iter()
                .flat_map(|l| l.concepts.iter()),
        );
        stack.extend(node.children.iter());
    }
    let clusivity = proto.grammar.has_clusivity();
    let concepts: BTreeMap<_, _> = concept_ids
        .into_iter()
        .filter_map(|id| {
            cat.lexicon.concept(id).map(|c| {
                (
                    id.clone(),
                    ConceptInfo {
                        gloss: c.gloss_in(clusivity).to_owned(),
                        pos: c.pos,
                        field: c.field.clone(),
                        swadesh: c.swadesh,
                    },
                )
            })
        })
        .collect();

    let mut used_grams: BTreeSet<String> = BTreeSet::new();
    let mut note = |gloss: &str| {
        used_grams.extend(gloss.split('.').map(str::to_owned));
        // Person-number values like 1SG gloss as 1 + SG.
        let digits = gloss.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
        let (digits, rest) = gloss.split_at(digits);
        if !digits.is_empty() {
            used_grams.insert(digits.to_owned());
            used_grams.extend(rest.split('.').map(str::to_owned));
        }
    };
    let mut stack = vec![&root];
    while let Some(node) = stack.pop() {
        let language = &node.language;
        for c in &language.grammar.morphology.categories {
            c.values.iter().for_each(|g| note(&g.0));
        }
        let sentences = &language.sentences;
        for s in sentences.examples.iter().chain(&sentences.text) {
            let morphs = s.words.iter().flat_map(|w| &w.morphs);
            morphs
                .filter(|m| m.grammatical)
                .for_each(|m| note(&m.gloss));
        }
        stack.extend(node.children.iter());
    }
    let abbreviations = cat
        .grammar
        .abbreviations
        .iter()
        .filter(|(k, _)| used_grams.contains(*k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    FamilyRecord {
        schema_version: crate::RECORD_SCHEMA_VERSION,
        engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        seed,
        data_fingerprint: cat.fingerprint.clone(),
        family_name,
        root,
        text_title,
        analysis,
        concepts,
        abbreviations,
    }
}

#[cfg(test)]
mod tests {
    use super::edit_distance;

    #[test]
    fn edit_distance_counts_insertions_deletions_and_changes() {
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("Piémp", "piémp"), 0);
        assert_eq!(edit_distance("Piémpun", "Piémpyn"), 1);
    }
}
