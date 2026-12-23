//! Putting a meaning into words: choosing the forms, and hanging them on the
//! tree the language's levers give.

use std::cell::Cell;

use super::catalogue::{
    Choice, Clause, Course, Head, Np, Oblique, ObliqueRole, Person, QuestionKind, Time,
};
use super::{GlossedMorph, PhraseLabel, Token, Tree, WordClass};
use crate::data::Catalogue;
use crate::grammar::catalogue::{Category, Gram, Host, PolarQuestion};
use crate::grammar::syntax::{Node, Phrase};
use crate::grammar::{self, Lever, Morphology, Niche, Placement, Role};
use crate::lexicon::Lexeme;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::forms::FormMaker;
use crate::phonology::word::{Morph, Word};
use crate::record::Language;

/// A tree under construction, holding its words.
#[derive(Clone, Debug)]
enum Draft {
    Phrase(PhraseLabel, Vec<Draft>),
    Word(WordClass, Token),
    /// The subject, object or verb of the clause, which can move.
    Part(Role, Box<Draft>),
    Moved(u8, Box<Draft>),
    Trace(u8),
    Dropped,
    Gap,
}

impl Draft {
    fn tokens(&self) -> Vec<&Token> {
        match self {
            Self::Phrase(_, children) => children.iter().flat_map(Self::tokens).collect(),
            Self::Word(_, t) => vec![t],
            Self::Part(_, d) | Self::Moved(_, d) => d.tokens(),
            Self::Trace(_) | Self::Dropped | Self::Gap => Vec::new(),
        }
    }

    /// Whether the first word said belongs to this part of the clause.
    fn starts_with(&self, role: Role) -> bool {
        match self {
            Self::Phrase(_, children) => children
                .iter()
                .find(|c| !c.tokens().is_empty())
                .is_some_and(|c| c.starts_with(role)),
            Self::Part(r, _) => *r == role,
            Self::Moved(_, d) => d.starts_with(role),
            Self::Word(..) | Self::Trace(_) | Self::Dropped | Self::Gap => false,
        }
    }

    /// Takes a part of the clause out, leaving a trace.
    fn take(&mut self, role: Role, id: u8) -> Option<Self> {
        match self {
            Self::Part(r, _) if *r == role => Some(std::mem::replace(self, Self::Trace(id))),
            Self::Phrase(_, children) => children.iter_mut().find_map(|c| c.take(role, id)),
            Self::Moved(_, d) => d.take(role, id),
            _ => None,
        }
    }

    /// Moves a part to the front of the clause, unless it is there already.
    /// `id` is for the movement.
    fn front(mut self, role: Role, id: u8) -> Self {
        if self.starts_with(role) {
            return self;
        }
        match self.take(role, id) {
            Some(part) => Self::Phrase(
                PhraseLabel::Complementizer,
                vec![Self::Moved(id, Box::new(part)), self],
            ),
            None => self,
        }
    }

    /// The finished tree; its words go to `words` in the order they are said.
    fn finish(self, words: &mut Vec<Token>) -> Tree {
        match self {
            Self::Phrase(label, children) => Tree::Phrase {
                label,
                children: children.into_iter().map(|c| c.finish(words)).collect(),
            },
            Self::Word(class, token) => {
                words.push(token);
                Tree::Word {
                    class,
                    index: words.len() - 1,
                }
            }
            Self::Part(_, d) => d.finish(words),
            Self::Moved(id, d) => Tree::Moved {
                id,
                tree: Box::new(d.finish(words)),
            },
            Self::Trace(id) => Tree::Trace { id },
            Self::Dropped => Tree::Dropped,
            Self::Gap => Tree::Gap,
        }
    }
}

/// Puts `x` before or after `y`.
fn ordered<T>(first: bool, x: T, y: T) -> Vec<T> {
    if first { vec![x, y] } else { vec![y, x] }
}

/// The phrases that take the places of a clause's words.
struct Parts {
    subject: Draft,
    verb: Draft,
    object: Option<Draft>,
    /// A recipient with no marking of its own, which stands before the
    /// object.
    bare_recipient: Option<Draft>,
    /// Other phrases of the verb phrase, on the side of the verb that the
    /// object is on.
    adjuncts: Vec<Draft>,
    /// The parts that have moved to the front, with the number of each
    /// movement.
    moved: Vec<(Role, u8)>,
}

/// One language, and what fills the slots of one sentence.
pub(super) struct Speaker<'a> {
    cat: &'a Catalogue,
    lang: &'a Language,
    choice: &'a Choice,
    /// Whether the speaker tells what they have only heard.
    reported: bool,
    /// How many movements the sentence has had: each has its own number.
    movements: Cell<u8>,
}

impl<'a> Speaker<'a> {
    pub fn new(cat: &'a Catalogue, lang: &'a Language, choice: &'a Choice, reported: bool) -> Self {
        Self {
            cat,
            lang,
            choice,
            reported,
            movements: Cell::new(0),
        }
    }

    fn next_movement(&self) -> u8 {
        self.movements.set(self.movements.get() + 1);
        self.movements.get()
    }

    /// A clause as a tree and its words. `None` if the language lacks a word
    /// for one of its concepts.
    pub fn say(&self, clause: &Clause) -> Option<(Tree, Vec<Token>)> {
        let draft = self.sentence(clause, &[], None)?;
        let mut words = Vec::new();
        let tree = draft.finish(&mut words);
        Some((tree, words))
    }

    fn set(&self, lever: Lever, niches: &[Niche]) -> bool {
        self.lang.grammar.syntax.is_among(lever, niches)
    }

    fn morphology(&self) -> &'a Morphology {
        &self.lang.grammar.morphology
    }

    fn lexeme(&self, concept: &str) -> Option<(&'a Lexeme, String)> {
        let lexeme = self.lang.lexicon.for_concept(concept)?;
        let info = self.cat.lexicon.concept(&ConceptId(concept.to_owned()))?;
        Some((lexeme, info.short_gloss().to_owned()))
    }

    fn token(&self, word: Word, morphs: Vec<GlossedMorph>, lexeme: Option<&Lexeme>) -> Token {
        Token {
            spelling: self.lang.orthography.spell(&word),
            word,
            morphs,
            lexeme: lexeme.map(|l| l.id),
            written: None,
        }
    }

    /// An uninflected word, with a grammatical gloss if one is given.
    fn plain(&self, class: WordClass, concept: &str, gram: Option<&str>) -> Option<Draft> {
        let (lexeme, gloss) = self.lexeme(concept)?;
        let morph = GlossedMorph {
            form: Morph(lexeme.form.segments()),
            gloss: gram.map_or(gloss, str::to_owned),
            grammatical: gram.is_some(),
        };
        let token = self.token(lexeme.form.clone(), vec![morph], Some(lexeme));
        Some(Draft::Word(class, token))
    }

    /// The value of a category to use: the first of `wanted` the language
    /// has, else its unmarked one.
    fn value(&self, category: Category, wanted: &[&str]) -> Option<Gram> {
        let systems = &self.morphology().categories;
        let system = systems.iter().find(|s| s.category == category)?;
        wanted
            .iter()
            .find_map(|w| system.values.iter().find(|g| g.0 == *w))
            .or(system.values.first())
            .cloned()
    }

    /// An inflected word and its particles, in order. A word with a sample
    /// paradigm has the forms given there; any other inflects regularly.
    fn inflect(
        &self,
        (lexeme, gloss): (&Lexeme, &str),
        gloss_is_gram: bool,
        class: WordClass,
        host: Host,
        morphology: &Morphology,
        spec: &[(Category, Gram)],
    ) -> Vec<Draft> {
        let phonology = &self.lang.phonology;
        let maker = FormMaker {
            words: &self.cat.phonology.words,
            frequency: &self.cat.phonology.segment_frequency,
            inventory: &phonology.inventory,
            phonotactics: &phonology.phonotactics,
            prosody: &phonology.prosody,
        };
        let shown = self
            .lang
            .grammar
            .paradigms
            .iter()
            .find(|p| p.lexeme == lexeme.id && p.host == host)
            .and_then(|p| {
                p.cells
                    .iter()
                    .find(|c| c.grams.iter().eq(spec.iter().map(|(_, g)| g)))
            })
            .cloned();
        let cell = shown.unwrap_or_else(|| morphology.inflect(&maker, lexeme, gloss, host, spec));
        self.split(cell, lexeme, (gloss, gloss_is_gram), class, morphology)
    }

    /// Divides a cell's morphemes among its words: those of the inflected
    /// word come first, then one for each particle, those before it first.
    fn split(
        &self,
        cell: grammar::Cell,
        lexeme: &Lexeme,
        (gloss, gloss_is_gram): (&str, bool),
        class: WordClass,
        morphology: &Morphology,
    ) -> Vec<Draft> {
        let exponent = |gloss: &str| {
            morphology.exponents.iter().find(|e| {
                let grams: Vec<&str> = e.grams.iter().map(|g| g.0.as_str()).collect();
                grams.join(".") == gloss
            })
        };
        let particles = cell.words.len().saturating_sub(1);
        let inside = cell.morphemes.len().saturating_sub(particles);
        let before = cell.morphemes[inside..]
            .iter()
            .filter(|m| {
                exponent(&m.gloss).is_some_and(|e| e.placement == Placement::ParticleBefore)
            })
            .count();
        let glossed: Vec<GlossedMorph> = cell
            .morphemes
            .iter()
            .map(|m| {
                let affix = exponent(&m.gloss).is_some();
                GlossedMorph {
                    form: m.form.clone(),
                    gloss: if affix { &m.gloss } else { gloss }.to_owned(),
                    grammatical: affix || gloss_is_gram,
                }
            })
            .collect();
        let (own, free) = glossed.split_at(inside);
        let mut free = free.iter();
        cell.words
            .into_iter()
            .enumerate()
            .map(|(i, word)| {
                if i == before {
                    let own: Vec<GlossedMorph> = own
                        .iter()
                        .filter(|m| !m.form.0.is_empty())
                        .cloned()
                        .collect();
                    // Nothing added: the word is its citation form.
                    let word = if own.len() == 1 && own[0].form.0 == lexeme.form.segments() {
                        lexeme.form.clone()
                    } else {
                        word
                    };
                    Draft::Word(class, self.token(word, own, Some(lexeme)))
                } else {
                    let morph = free.next().cloned().into_iter().collect();
                    Draft::Word(WordClass::Particle, self.token(word, morph, None))
                }
            })
            .collect()
    }

    /// The person a verb agrees with. `modified` is that of the noun a
    /// relative clause belongs to.
    fn person(np: &Np, modified: Option<Person>) -> Person {
        match np.head {
            _ if np.and.is_some() => Person::Pl3,
            Head::Pronoun(p) => p,
            Head::Gap => modified.unwrap_or(Person::Sg3),
            Head::Noun(_) if np.plural => Person::Pl3,
            Head::Noun(_) | Head::Question(_) => Person::Sg3,
        }
    }

    /// A pronoun or question word. It takes case, but no marking of number
    /// or definiteness alone: those are part of its meaning.
    fn pronoun(
        &self,
        concept: &str,
        gram: Option<&str>,
        plural: bool,
        cases: &[&str],
    ) -> Option<Draft> {
        let (lexeme, gloss) = self.lexeme(concept)?;
        let case = self.value(Category::Case, cases);
        if case.is_none() || case == self.value(Category::Case, &[]) {
            return self.plain(WordClass::Pronoun, concept, gram);
        }
        let mut morphology = self.morphology().clone();
        morphology
            .exponents
            .retain(|e| e.categories.contains(&Category::Case));
        let spec = self.noun_spec(plural, gram.is_none(), cases);
        let gloss = gram.unwrap_or(&gloss);
        let words = self.inflect(
            (lexeme, gloss),
            gram.is_some(),
            WordClass::Pronoun,
            Host::Noun,
            &morphology,
            &spec,
        );
        Some(Self::group(PhraseLabel::Noun, words))
    }

    fn noun_spec(&self, plural: bool, indefinite: bool, cases: &[&str]) -> Vec<(Category, Gram)> {
        let number: &[&str] = if plural { &["PL"] } else { &["SG"] };
        let definite: &[&str] = if indefinite { &["INDF"] } else { &["DEF"] };
        self.morphology()
            .host_categories(Host::Noun)
            .iter()
            .filter_map(|s| {
                let wanted = match s.category {
                    Category::Number => number,
                    Category::Definiteness => definite,
                    Category::Case => cases,
                    _ => &[],
                };
                Some((s.category, self.value(s.category, wanted)?))
            })
            .collect()
    }

    fn group(label: PhraseLabel, mut children: Vec<Draft>) -> Draft {
        if children.len() == 1 {
            children.remove(0)
        } else {
            Draft::Phrase(label, children)
        }
    }

    /// A noun phrase in the first of `cases` the language has.
    fn noun_phrase(&self, np: &Np, cases: &[&str]) -> Option<Draft> {
        if let Some(second) = &np.and {
            let first = Np {
                and: None,
                ..np.clone()
            };
            return Some(Draft::Phrase(
                PhraseLabel::Noun,
                vec![
                    self.noun_phrase(&first, cases)?,
                    self.plain(WordClass::Conjunction, "and", None)?,
                    self.noun_phrase(second, cases)?,
                ],
            ));
        }
        let term = match &np.head {
            Head::Gap => return Some(Draft::Gap),
            Head::Pronoun(p) => {
                let exclusive = *p == Person::Pl1 && self.lexeme("we_incl").is_some();
                let gloss = if exclusive { "1PL.EXCL" } else { p.gloss() };
                return self.pronoun(p.concept(), Some(gloss), p.is_plural(), cases);
            }
            Head::Question(t) => {
                return self.pronoun(t.concept(self.choice)?, None, false, cases);
            }
            Head::Noun(t) => t,
        };
        let (lexeme, gloss) = self.lexeme(term.concept(self.choice)?)?;
        let spec = self.noun_spec(np.plural, np.indefinite, cases);
        let mut children = self.inflect(
            (lexeme, &gloss),
            false,
            WordClass::Noun,
            Host::Noun,
            self.morphology(),
            &spec,
        );
        let mut add = |first: bool, x: Draft| {
            let at = if first { 0 } else { children.len() };
            children.insert(at, x);
        };
        if let Some(t) = &np.adjective {
            let concept = t.concept(self.choice)?;
            let common = &self.cat.sentences.common_adjectives;
            let niche: &[Niche] = if common.iter().any(|c| c.0 == concept) {
                &[Niche::CommonAdjective]
            } else {
                &[]
            };
            add(
                self.set(Lever::AdjectiveFirst, niche),
                self.plain(WordClass::Adjective, concept, None)?,
            );
        }
        if let Some(owner) = &np.possessor {
            let niche: &[Niche] = if matches!(owner.head, Head::Pronoun(_)) {
                &[Niche::PronounPossessor]
            } else {
                &[]
            };
            add(
                self.set(Lever::GenitiveFirst, niche),
                self.noun_phrase(owner, &["GEN"])?,
            );
        }
        let noun = Draft::Phrase(PhraseLabel::Noun, children);
        let Some(relative) = &np.relative else {
            return Some(noun);
        };
        let first = self.set(Lever::RelativeFirst, &[]);
        let clause = self.sentence(
            relative,
            &[Niche::Subordinate],
            Some(Self::person(np, None)),
        )?;
        // The marker stands between the noun and the clause.
        let clause = self.introduced(
            clause,
            match &self.lang.grammar.syntax.relativizer {
                Some(c) => Some(self.plain(WordClass::Complementizer, &c.0, Some("REL"))?),
                None => None,
            },
            !first,
        );
        Some(Draft::Phrase(
            PhraseLabel::Noun,
            ordered(first, clause, noun),
        ))
    }

    /// A clause with the word that introduces it, if there is one, before
    /// or after it.
    fn introduced(&self, clause: Draft, word: Option<Draft>, before: bool) -> Draft {
        match word {
            Some(w) => Draft::Phrase(PhraseLabel::Complementizer, ordered(before, w, clause)),
            None => clause,
        }
    }

    /// The cases of a transitive verb's object, best first.
    const OBJECT: &'static [&'static str] = &["ACC"];

    /// An oblique phrase, and whether case or an adposition marks it. An
    /// adposition is used where the language has no case for the role, or
    /// sound change has made it the same as the object's.
    fn oblique(&self, o: &Oblique) -> Option<(Draft, bool)> {
        let bare = self.noun_phrase(&o.np, Self::OBJECT)?;
        let words =
            |d: &Draft| -> Vec<Word> { d.tokens().iter().map(|t| t.word.clone()).collect() };
        let has = |case: &&&str| {
            self.value(Category::Case, &[**case])
                .is_some_and(|g| g.0 == **case)
        };
        if let Some(case) = o.role.cases().iter().find(has) {
            let marked = self.noun_phrase(&o.np, &[*case])?;
            // The ending may have worn away altogether.
            let overt = marked
                .tokens()
                .iter()
                .flat_map(|t| &t.morphs)
                .any(|m| m.grammatical && m.gloss.split('.').any(|g| g == *case));
            if overt && words(&marked) != words(&bare) {
                return Some((marked, true));
            }
        }
        let Some(word) = &o.word else {
            return Some((bare, false));
        };
        let word = self.plain(WordClass::Adposition, word.concept(self.choice)?, None)?;
        let after = self.set(Lever::Postpositions, &[]);
        let children = ordered(!after, word, bare);
        Some((Draft::Phrase(PhraseLabel::Adposition, children), true))
    }

    /// The verb with its particles and negator.
    fn verb(&self, c: &Clause, niches: &[Niche], person: Person) -> Option<Draft> {
        let concept = c.verb.concept(self.choice)?;
        let (lexeme, gloss) = self.lexeme(concept)?;
        let form = |negative: bool| {
            let spec = self.verb_spec(c, person, negative);
            self.inflect(
                (lexeme, &gloss),
                false,
                WordClass::Verb,
                Host::Verb,
                self.morphology(),
                &spec,
            )
        };
        let mut words = form(c.negative);
        if c.negative {
            let said = |v: &[Draft]| -> Vec<Word> {
                let tokens = v.iter().flat_map(Draft::tokens);
                tokens.map(|t| t.word.clone()).collect()
            };
            // Without a negative form of the verb, the word for 'not'.
            if said(&words) == said(&form(false)) {
                let not = self.plain(WordClass::Particle, "not", Some("NEG"))?;
                let at = if self.set(Lever::NegationBeforeVerb, niches) {
                    0
                } else {
                    words.len()
                };
                words.insert(at, not);
            }
        }
        Some(Self::group(PhraseLabel::VerbGroup, words))
    }

    fn verb_spec(&self, c: &Clause, person: Person, negative: bool) -> Vec<(Category, Gram)> {
        self.morphology()
            .host_categories(Host::Verb)
            .iter()
            .filter_map(|s| {
                let agreement = [person.gloss(), "1PL.EXCL"];
                let wanted: &[&str] = match s.category {
                    Category::Tense => match c.tense {
                        Time::Remote => &["REM", "PST", "NFUT"],
                        Time::Past => &["PST", "NFUT"],
                        Time::Present => &["PRS", "NFUT"],
                        Time::Future => &["FUT"],
                    },
                    Category::Aspect => match (c.aspect, c.tense) {
                        (Course::Completed, Time::Past | Time::Remote) => &["PFV"],
                        (Course::Habitual, _) => &["HAB", "IPFV"],
                        (Course::Completed | Course::Ongoing, _) => &["IPFV"],
                    },
                    Category::Evidentiality if self.reported => &["REP"],
                    Category::Agreement if person == Person::Pl1 => &agreement,
                    Category::Agreement => &agreement[..1],
                    Category::Negation if negative => &["NEG"],
                    Category::Interrogative if c.question.is_some() => &["Q"],
                    _ => &[],
                };
                Some((s.category, self.value(s.category, wanted)?))
            })
            .collect()
    }

    /// A clause and those joined to it.
    fn sentence(&self, c: &Clause, niches: &[Niche], modified: Option<Person>) -> Option<Draft> {
        let mut out = self.clause(c, niches, modified)?;
        if let Some(second) = &c.and {
            out = Draft::Phrase(
                PhraseLabel::Sentence,
                vec![
                    out,
                    self.plain(WordClass::Conjunction, "and", None)?,
                    self.sentence(second, niches, modified)?,
                ],
            );
        }
        // The conjunction ends its clause where verbs and adpositions end
        // their phrases, and such a clause comes first, as a condition does
        // everywhere (WALS 94A; Diessel 2001).
        let last = self.set(Lever::VerbFinal, &[]) && self.set(Lever::Postpositions, &[]);
        for (word, clause, first) in [("because", &c.because, last), ("if", &c.condition, true)] {
            if let Some(clause) = clause {
                let clause = self.sentence(clause, &[Niche::Subordinate], None)?;
                let word = self.plain(WordClass::Complementizer, word, None)?;
                let clause = self.introduced(clause, Some(word), !last);
                out = Draft::Phrase(PhraseLabel::Sentence, ordered(first, clause, out));
            }
        }
        Some(out)
    }

    fn clause(&self, c: &Clause, niches: &[Niche], modified: Option<Person>) -> Option<Draft> {
        let asks = |np: &Np| matches!(np.head, Head::Question(_));
        let asked = if asks(&c.subject) {
            Some(Role::Subject)
        } else {
            c.object.as_ref().filter(|o| asks(o)).map(|_| Role::Object)
        };
        let is_pronoun = |np: &Np| matches!(np.head, Head::Pronoun(_));
        let mut here = niches.to_vec();
        if asked.is_some() || c.question.is_some() {
            here.push(Niche::Question);
        }
        if c.object.as_ref().is_some_and(is_pronoun) {
            here.push(Niche::PronounObject);
        }
        if c.topic {
            here.push(Niche::Topic);
        }
        let node = self.lang.grammar.syntax.clause_among(&here);
        let verb_final = self.set(Lever::VerbFinal, &here);

        let transitive = c.object.is_some() || c.that.is_some();
        let subject_cases: &[&str] = if transitive { &["ERG"] } else { &[] };
        let mut pro_niches = here.clone();
        if c.subject.same {
            pro_niches.push(Niche::SameSubject);
        }
        let subject = if is_pronoun(&c.subject) && self.set(Lever::ProDrop, &pro_niches) {
            Draft::Dropped
        } else {
            self.noun_phrase(&c.subject, subject_cases)?
        };
        let person = Self::person(&c.subject, modified);
        let mut parts = Parts {
            subject,
            verb: self.verb(c, &here, person)?,
            object: None,
            bare_recipient: None,
            adjuncts: Vec::new(),
            moved: Vec::new(),
        };
        if let Some(np) = &c.object {
            parts.object = Some(self.noun_phrase(np, Self::OBJECT)?);
        } else if let Some(np) = &c.noun {
            parts.object = Some(self.noun_phrase(np, &[])?);
        } else if let Some(t) = &c.adjective {
            let concept = t.concept(self.choice)?;
            parts.object = Some(self.plain(WordClass::Adjective, concept, None)?);
        }
        for o in &c.obliques {
            let (phrase, marked) = self.oblique(o)?;
            if marked || o.role != ObliqueRole::Recipient {
                parts.adjuncts.push(phrase);
            } else {
                parts.bare_recipient = Some(phrase);
            }
        }
        let mut last = None;
        if let Some(that) = &c.that {
            let clause = self.sentence(that, &[Niche::Subordinate], None)?;
            let word = match &self.lang.grammar.syntax.complementizer {
                Some(c) => Some(self.plain(WordClass::Complementizer, &c.0, Some("COMP"))?),
                None => None,
            };
            // The marker stands on the side of the verb.
            let clause = self.introduced(clause, word, !verb_final);
            // After the verb, a clause comes last of all, past the subject.
            if verb_final {
                parts.object = Some(clause);
            } else {
                last = Some(clause);
            }
        }

        // A gap is silent wherever it is, so it does not move.
        let gap = matches!(parts.object, Some(Draft::Gap));
        for role in traces(&node) {
            let there = role != Role::Object || (parts.object.is_some() && !gap);
            if there {
                parts.moved.push((role, self.next_movement()));
            }
        }
        let mut out = Self::hang(&node, &mut parts, false)?;
        if let Some(clause) = last {
            out = Draft::Phrase(PhraseLabel::Sentence, vec![out, clause]);
        }
        if let Some(role) = asked
            && self.set(Lever::WhInitial, &here)
        {
            out = out.front(role, self.next_movement());
        }
        if c.question == Some(QuestionKind::Polar) {
            out = self.polar(out, &here);
        }
        Some(out)
    }

    /// Marks a yes–no question that the verb does not mark.
    fn polar(&self, out: Draft, niches: &[Niche]) -> Draft {
        let syntax = &self.lang.grammar.syntax;
        match (syntax.polar_question, &syntax.question_particle) {
            (PolarQuestion::Particle, Some(word)) => {
                let morph = GlossedMorph {
                    form: Morph(word.segments()),
                    gloss: "Q".to_owned(),
                    grammatical: true,
                };
                let token = self.token(word.clone(), vec![morph], None);
                let particle = Draft::Word(WordClass::Particle, token);
                let last = self.set(Lever::QuestionParticleFinal, niches);
                self.introduced(out, Some(particle), !last)
            }
            // The verb changes places with the subject.
            (PolarQuestion::WordOrder, _) if out.starts_with(Role::Verb) => {
                out.front(Role::Subject, self.next_movement())
            }
            (PolarQuestion::WordOrder, _) => out.front(Role::Verb, self.next_movement()),
            _ => out,
        }
    }

    /// Replaces the words of a clause's tree with the parts that have their
    /// roles. `None` for a place that nothing fills. `inner` says whether
    /// the node is within the verb phrase.
    fn hang(node: &Node, parts: &mut Parts, inner: bool) -> Option<Draft> {
        let movement = |parts: &Parts, role: Role| {
            let found = parts.moved.iter().find(|(r, _)| *r == role);
            found.map(|(_, id)| *id)
        };
        match node {
            Node::Word(Role::Object) if !inner && matches!(parts.object, Some(Draft::Gap)) => None,
            Node::Word(role) => {
                let part = match role {
                    Role::Subject => std::mem::replace(&mut parts.subject, Draft::Dropped),
                    Role::Verb => std::mem::replace(&mut parts.verb, Draft::Dropped),
                    Role::Object => parts.object.take()?,
                };
                let part = Draft::Part(*role, Box::new(part));
                Some(match movement(parts, *role) {
                    Some(id) => Draft::Moved(id, Box::new(part)),
                    None => part,
                })
            }
            Node::Trace(role) => match movement(parts, *role) {
                Some(id) => Some(Draft::Trace(id)),
                None => parts.object.take(),
            },
            Node::Phrase(Phrase::Clause, children) => {
                let filled: Vec<Draft> = children
                    .iter()
                    .filter_map(|c| Self::hang(c, parts, false))
                    .collect();
                Some(Self::group(PhraseLabel::Sentence, filled))
            }
            Node::Phrase(Phrase::VerbPhrase, children) => {
                let is_verb =
                    |n: &Node| matches!(n, Node::Word(Role::Verb) | Node::Trace(Role::Verb));
                let verb_final = children.last().is_some_and(is_verb);
                let mut filled = Vec::new();
                for c in children {
                    if !is_verb(c) {
                        filled.extend(parts.bare_recipient.take());
                    }
                    filled.extend(Self::hang(c, parts, true));
                }
                let adjuncts = std::mem::take(&mut parts.adjuncts);
                let at = if verb_final { 0 } else { filled.len() };
                filled.splice(at..at, adjuncts);
                Some(Draft::Phrase(PhraseLabel::Verb, filled))
            }
        }
    }
}

/// The roles of the words that a clause's tree has traces of.
fn traces(node: &Node) -> Vec<Role> {
    match node {
        Node::Trace(r) => vec![*r],
        Node::Phrase(_, children) => children.iter().flat_map(traces).collect(),
        Node::Word(_) => Vec::new(),
    }
}
