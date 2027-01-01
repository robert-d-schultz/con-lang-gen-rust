//! Putting a meaning into words: choosing the forms, and hanging them on the
//! tree the language's levers give.

use std::cell::Cell;

use super::catalogue::{
    Choice, Clause, Course, Evidence, FocusPart, Head, Link, Np, Oblique, ObliqueRole, Paired,
    Person, QuestionKind, Stance, Term, Time, VoiceKind,
};
use super::{GlossedMorph, PhraseLabel, Token, Tree, WordClass};
use crate::data::Catalogue;
use crate::grammar::construction::{Construction, Linker, Pattern};
use crate::grammar::functions::{ArticleRange, ClassifierUse, Reference};
use crate::grammar::syntax::{Node, Phrase};
use crate::grammar::terms::{Category, Host, INCLUSIVE, OF_OBJECT, PolarQuestion};
use crate::grammar::uses::Use;
use crate::grammar::{self, Lever, Morphology, Niche, Placement, Role};
use crate::language::Language;
use crate::lexicon::catalogue::AffixUse;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::catalogue::Gram;
use crate::lexicon::formation::derive;
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{Lexeme, LexemeId};
use crate::phonology::orthography::Orthography;
use crate::phonology::word::{Morph, Word};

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

/// Whom a clause speaks of without naming them, as its verb may agree with
/// them.
#[derive(Clone)]
pub(super) struct Referent {
    person: Person,
    /// How many they are, if it is known.
    count: Option<u32>,
    /// Whether 'we' takes in the one spoken to.
    inclusive: bool,
    gender: Option<Gram>,
    /// Whether they are people or animals.
    animate: bool,
}

/// What the number of a noun, or of what agrees with it, has to say.
const fn amount(plural: bool, count: Option<u32>) -> Use {
    match (plural, count) {
        (false, _) => Use::One,
        (true, Some(2)) => Use::Two,
        (true, Some(3)) => Use::Three,
        (true, Some(4..=6)) => Use::Few,
        (true, _) => Use::Many,
    }
}

impl Referent {
    /// The values of agreement that fit, best first, with the numbers that say
    /// how many they are.
    fn values(&self, numbers: &[&str]) -> Vec<String> {
        if !self.person.is_plural() {
            return vec![self.person.gloss().to_owned()];
        }
        let person = self.person.gloss().trim_end_matches("PL");
        let all = numbers.iter().flat_map(|n| {
            let both = format!("{person}{n}");
            let kind = if self.inclusive { "INCL" } else { "EXCL" };
            [format!("{both}.{kind}"), both]
        });
        all.collect()
    }
}

/// What a clause knows from those around it.
#[derive(Clone, Copy, Default)]
struct Context<'a> {
    /// The noun that a relative clause belongs to.
    modified: Option<&'a Referent>,
    /// The subject of the clause before.
    before: Option<&'a Referent>,
}

impl<'a> Context<'a> {
    /// The same for a clause that follows one with this subject.
    const fn after(self, subject: &'a Referent) -> Self {
        Self {
            before: Some(subject),
            ..self
        }
    }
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
    pub(super) cat: &'a Catalogue,
    pub(super) lang: &'a Language,
    orthography: &'a Orthography,
    pub(super) choice: &'a Choice,
    /// How the speaker knows what they tell.
    evidence: Evidence,
    /// Whether all of it is said with emphasis.
    emphatic: bool,
    /// How many movements the sentence has had: each has its own number.
    movements: Cell<u8>,
}

impl<'a> Speaker<'a> {
    pub fn new(
        cat: &'a Catalogue,
        (lang, orthography): (&'a Language, &'a Orthography),
        choice: &'a Choice,
        evidence: Evidence,
    ) -> Self {
        Self {
            cat,
            lang,
            orthography,
            choice,
            evidence,
            emphatic: false,
            movements: Cell::new(0),
        }
    }

    pub const fn emphatic(mut self, emphatic: bool) -> Self {
        self.emphatic = emphatic;
        self
    }

    fn next_movement(&self) -> u8 {
        self.movements.set(self.movements.get() + 1);
        self.movements.get()
    }

    /// A clause as a tree and its words. `None` if the language lacks a word
    /// for one of its concepts.
    pub fn say(&self, clause: &Clause) -> Option<(Tree, Vec<Token>)> {
        let draft = self.sentence(clause, &[], Context::default())?;
        let mut words = Vec::new();
        let tree = draft.finish(&mut words);
        Some((tree, words))
    }

    fn set(&self, lever: Lever, niches: &[Niche]) -> bool {
        let syntax = &self.lang.grammar.syntax;
        if !self.emphatic {
            return syntax.is_among(lever, niches);
        }
        let mut here = niches.to_vec();
        here.push(Niche::Emphasis);
        syntax.is_among(lever, &here)
    }

    pub(super) fn morphology(&self) -> &'a Morphology {
        &self.lang.grammar.morphology
    }

    fn lexeme(&self, concept: &str) -> Option<(&'a Lexeme, String)> {
        let lexeme = self.lang.lexicon.for_concept(concept)?;
        let info = self.cat.lexicon.concept(&ConceptId(concept.to_owned()))?;
        Some((lexeme, info.short_gloss().to_owned()))
    }

    fn token(&self, word: Word, morphs: Vec<GlossedMorph>, lexeme: Option<&Lexeme>) -> Token {
        Token {
            spelling: self.orthography.spell(&word),
            word,
            morphs,
            // A word made on the spot is in no lexicon.
            lexeme: lexeme.map(|l| l.id).filter(|id| id.0 != u32::MAX),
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
        let maker = FormMaker::of(self.cat, self.lang);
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
        self.split(
            cell,
            lexeme,
            (gloss, gloss_is_gram),
            class,
            (morphology, spec),
        )
    }

    /// Divides a cell's morphemes among its words: those of the inflected
    /// word come first, then one for each particle, those before it first.
    fn split(
        &self,
        cell: grammar::Cell,
        lexeme: &Lexeme,
        (gloss, gloss_is_gram): (&str, bool),
        class: WordClass,
        (morphology, spec): (&Morphology, &[(Category, Gram)]),
    ) -> Vec<Draft> {
        // Two categories may have values of one name, as the case of nouns
        // and that of pronouns do, so only what these values have counts.
        let says = |(c, g): (&Category, &Gram)| spec.iter().any(|(sc, sg)| (sc, sg) == (c, g));
        let ours = |e: &&grammar::Exponent| e.categories.iter().zip(&e.grams).all(says);
        let exponents = || morphology.exponents.iter().filter(ours);
        let particles = cell.words.len().saturating_sub(1);
        let inside = cell.morphemes.len().saturating_sub(particles);
        let before = cell.morphemes[inside..]
            .iter()
            .filter(|m| {
                let mut free = exponents().filter(|e| e.placement.is_particle());
                let e = free.find(|e| e.gloss() == m.gloss);
                e.is_some_and(|e| e.placement == Placement::ParticleBefore)
            })
            .count();
        let glossed: Vec<GlossedMorph> = cell
            .morphemes
            .iter()
            .map(|m| {
                let affix = exponents().any(|e| e.gloss() == m.gloss);
                // A stem may say more by a change of its own.
                let own = m.gloss.split_once('\\');
                GlossedMorph {
                    form: m.form.clone(),
                    gloss: match own {
                        _ if affix => m.gloss.clone(),
                        Some((_, value)) => format!("{gloss}\\{value}"),
                        None => gloss.to_owned(),
                    },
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

    /// The person a verb agrees with. `modified` is the noun that a relative
    /// clause belongs to.
    pub(super) fn person(np: &Np, modified: Option<&Referent>) -> Person {
        match np.head {
            _ if np.and.is_some() => Person::Pl3,
            Head::Pronoun(p) => p,
            Head::Gap => modified.map_or(Person::Sg3, |m| m.person),
            Head::Noun(_) if np.plural || np.number.is_some_and(|n| n > 1) => Person::Pl3,
            Head::Noun(_) | Head::Question(_) => Person::Sg3,
        }
    }

    /// How many a noun phrase means, if it says.
    fn count(np: &Np) -> Option<u32> {
        match &np.and {
            None => np.number.or(np.amount),
            Some(second) => {
                let one = |np: &Np| {
                    let single = matches!(np.head, Head::Noun(_) | Head::Pronoun(_));
                    single && np.and.is_none() && !Self::person(np, None).is_plural()
                };
                let first = Np {
                    and: None,
                    ..np.clone()
                };
                (one(&first) && one(second)).then_some(2)
            }
        }
    }

    /// A personal pronoun, with the gender of what it stands for.
    fn personal(
        &self,
        np: &Np,
        person: Person,
        gender: Option<&Gram>,
        cases: &[&str],
    ) -> Option<Draft> {
        let both = person == Person::Pl1 && self.lexeme(INCLUSIVE).is_some();
        let (concept, gloss) = match both {
            true if np.inclusive => (INCLUSIVE, "1PL.INCL"),
            true => (person.concept(), "1PL.EXCL"),
            false => (person.concept(), person.gloss()),
        };
        let gender: Vec<&str> = gender.iter().map(|g| g.0.as_str()).collect();
        let number = self.said_by(amount(true, np.number));
        let more = [
            (Category::PronounGender, &gender[..]),
            (Category::PronounNumber, &number[..]),
        ];
        let more = more.into_iter().filter(|(c, _)| c.is_of(Some(person)));
        self.pronoun(concept, Some(gloss), cases, more)
    }

    /// A pronoun or question word, in the first of `cases` that pronouns
    /// have and with the values of other categories that `more` wants.
    fn pronoun<'w>(
        &self,
        concept: &str,
        gram: Option<&str>,
        cases: &[&str],
        more: impl IntoIterator<Item = (Category, &'w [&'w str])>,
    ) -> Option<Draft> {
        let (lexeme, gloss) = self.lexeme(concept)?;
        let more: Vec<(Category, &[&str])> = more.into_iter().collect();
        let systems = self.morphology().host_categories(Host::Pronoun);
        let spec = systems.iter().filter_map(|s| {
            let wanted = if s.category == Category::PronounCase {
                cases
            } else {
                more.iter().find(|(c, _)| *c == s.category)?.1
            };
            Some((s.category, self.value(s.category, wanted)?))
        });
        let spec: Vec<(Category, Gram)> = spec.collect();
        if spec.is_empty() {
            return self.plain(WordClass::Pronoun, concept, gram);
        }
        let gloss = gram.unwrap_or(&gloss);
        let words = self.inflect(
            (lexeme, gloss),
            gram.is_some(),
            WordClass::Pronoun,
            Host::Pronoun,
            self.morphology(),
            &spec,
        );
        Some(Self::group(PhraseLabel::Noun, words))
    }

    /// Who the subject of a clause is. A pronoun for the subject of the
    /// clause before has its gender.
    fn referent(&self, np: &Np, context: Context<'_>) -> Referent {
        let gender = match (&np.head, context) {
            (Head::Gap, Context { modified: x, .. }) => x.and_then(|r| r.gender.clone()),
            (
                Head::Pronoun(_),
                Context {
                    before: Some(x), ..
                },
            ) if np.same && np.stands_for.is_none() => x.gender.clone(),
            _ => self.gender(np),
        };
        Referent {
            person: Self::person(np, context.modified),
            count: match context.modified {
                Some(x) if matches!(np.head, Head::Gap) => x.count,
                _ => Self::count(np),
            },
            inclusive: np.inclusive,
            gender,
            animate: match (&np.head, context.modified) {
                (Head::Gap, Some(x)) => x.animate,
                _ => self.is_animate(np),
            },
        }
    }

    /// Whether a noun phrase names people or animals. Pronouns do, unless
    /// they stand for a thing, and so does 'who'.
    fn is_animate(&self, np: &Np) -> bool {
        let concept = match (&np.head, &np.stands_for) {
            (Head::Noun(t), _) | (Head::Pronoun(_), Some(t)) => t.concept(self.choice),
            (Head::Question(t), _) => return t.concept(self.choice) != Some("what"),
            _ => return true,
        };
        let concept = concept.unwrap_or_default();
        self.is_among(concept, "human") || self.is_among(concept, "animal")
    }

    /// Whether an object is one of those that a pattern takes in.
    fn takes_in(pattern: Option<Pattern>, np: &Np, animate: bool) -> bool {
        match pattern {
            // 'What' asks for a thing not yet known, 'who' for a person.
            Some(Pattern::Definite) => match np.head {
                Head::Question(_) => animate,
                _ => !np.indefinite,
            },
            Some(Pattern::Animate) => animate,
            _ => true,
        }
    }

    /// What the verb says of its object: whom it is, if it is one of those
    /// that the verb agrees with. Where the recipient is as bare as the
    /// thing given, it is the one (Dryer 1986).
    fn object_values(&self, c: &Clause, context: Context<'_>) -> Vec<String> {
        let mut obliques = c.obliques.iter();
        let recipient = obliques.find(|o| o.role == ObliqueRole::SecondObject);
        let Some(np) = recipient.map(|o| &o.np).or(c.object.as_ref()) else {
            return Vec::new();
        };
        // 'Self' and 'each other' are nobody besides the subject.
        if np.worn.is_some() {
            return Vec::new();
        }
        let who = self.referent(np, context);
        let pattern = (self.lang.grammar.syntax).pattern(Construction::ObjectIndexing);
        if !Self::takes_in(pattern, np, who.animate) {
            return Vec::new();
        }
        let all = self.agreement(&who).into_iter();
        all.map(|v| format!("{v}{OF_OBJECT}")).collect()
    }

    /// The gender of a noun phrase, by its noun. A pronoun has that of the
    /// noun it stands for, if the data say which, and otherwise that of the
    /// male or, in a language without sexes, of the human.
    fn gender(&self, np: &Np) -> Option<Gram> {
        let rules = self.morphology().gender.as_ref()?;
        let of_people = |group: &str| {
            let rule = rules.meanings.iter().find(|r| r.group == group);
            rule.map(|r| r.gender.clone())
        };
        let own = match &np.head {
            Head::Noun(t) => self.noun_gender(t),
            Head::Gap => None,
            Head::Pronoun(_) if let Some(t) = &np.stands_for => self.noun_gender(t),
            Head::Pronoun(_) | Head::Question(_) => {
                of_people("male").or_else(|| of_people("human"))
            }
        };
        let Some(second) = &np.and else { return own };
        // Two genders joined have that of the nouns no rule covers.
        if self.gender(second) == own {
            own
        } else {
            Some(rules.otherwise.clone())
        }
    }

    /// The gender of a noun, or of what it means where only pronouns show
    /// any.
    fn noun_gender(&self, noun: &Term) -> Option<Gram> {
        let concept = noun.concept(self.choice)?;
        let lexeme = self.lexeme(concept)?.0;
        let by_meaning = || {
            let rules = self.morphology().gender.as_ref()?;
            let concept = self.cat.lexicon.concept(&ConceptId(concept.to_owned()));
            Some(rules.of(&self.cat.grammar.groups, concept, &lexeme.form.segments()))
        };
        lexeme.gender.clone().or_else(by_meaning)
    }

    /// The values of agreement with someone, best first.
    fn agreement(&self, who: &Referent) -> Vec<String> {
        who.values(&self.said_by(amount(true, who.count)))
    }

    /// The values that say something, best first.
    fn said_by(&self, name: Use) -> Vec<&'a str> {
        self.cat.grammar.uses.by(name).collect()
    }

    /// An adjective or demonstrative, which agrees with its noun.
    fn modifier(
        &self,
        class: WordClass,
        concept: &str,
        gender: Option<&Gram>,
        amount: Use,
    ) -> Option<Draft> {
        let (lexeme, gloss) = self.lexeme(concept)?;
        let gender: Vec<&str> = gender.iter().map(|g| g.0.as_str()).collect();
        let number = self.said_by(amount);
        let systems = self.morphology().host_categories(Host::Adjective);
        if systems.is_empty() {
            return self.plain(class, concept, None);
        }
        let spec: Vec<(Category, Gram)> = systems
            .iter()
            .filter_map(|s| {
                let wanted = match s.category {
                    Category::Gender => &gender[..],
                    Category::NumberConcord => &number[..],
                    _ => &[],
                };
                Some((s.category, self.value(s.category, wanted)?))
            })
            .collect();
        let words = self.inflect(
            (lexeme, &gloss),
            false,
            class,
            Host::Adjective,
            self.morphology(),
            &spec,
        );
        Some(Self::group(PhraseLabel::Noun, words))
    }

    /// Whether the noun itself says whose it is, and by which value: a
    /// pronoun's person always, a noun's only where no case marks it.
    fn possessor(&self, owner: &Np) -> Option<Gram> {
        let person = match owner.head {
            Head::Pronoun(p) => p,
            _ if self
                .value(Category::Case, &self.said_by(Use::Owner))
                .is_some_and(|g| g.0 == "GEN") =>
            {
                return None;
            }
            _ => Self::person(owner, None),
        };
        let wanted = format!("{}.POSS", person.gloss());
        let found = self.value(Category::Possessor, &[&wanted])?;
        (found.0 == wanted).then_some(found)
    }

    fn noun_spec(
        &self,
        amount: Use,
        article: Option<&Gram>,
        possessor: Option<&Gram>,
        cases: &[&str],
    ) -> Vec<(Category, Gram)> {
        let number = self.said_by(amount);
        let article: Vec<&str> = article.iter().map(|g| g.0.as_str()).collect();
        let owner: Vec<&str> = possessor.iter().map(|g| g.0.as_str()).collect();
        self.morphology()
            .host_categories(Host::Noun)
            .iter()
            .filter_map(|s| {
                let wanted = match s.category {
                    Category::Number => &number[..],
                    Category::Definiteness => &article[..],
                    Category::Possessor => &owner[..],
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

    /// Whether a concept is one of a group of meanings.
    fn is_among(&self, concept: &str, group: &str) -> bool {
        let info = self.cat.lexicon.concept(&ConceptId(concept.to_owned()));
        let group = self.cat.grammar.groups.get(group);
        group.zip(info).is_some_and(|(g, info)| g.has(info))
    }

    /// The article of a noun phrase, by what it does in the talk. One that
    /// only brings in new things counts them as well, so it does not go with
    /// a number, a plural or a mass.
    fn article(&self, np: &Np, concept: &str, plural: bool) -> Option<&'a Gram> {
        let usual = if np.indefinite {
            Reference::Incidental
        } else {
            Reference::Unique
        };
        let gram = self
            .morphology()
            .article_for(np.reference.unwrap_or(usual))?;
        let range = ArticleRange::of(gram)?;
        let counted = np.number.is_some() || np.quantifier.is_some();
        let owned = np.demonstrative.is_some() || np.possessor.is_some();
        let stacks = self.lang.grammar.syntax.article_stacks;
        let barred = (owned && !stacks)
            || np.quantifier.is_some()
            || (range.is_indefinite()
                && (counted || plural || owned || self.is_among(concept, "mass")));
        (!barred).then_some(gram)
    }

    /// An article that is a word, before or after what it goes with.
    fn article_word(&self, gram: &Gram) -> Option<(bool, Draft)> {
        let mut all = self.morphology().exponents.iter();
        let e = all.find(|e| {
            e.categories == [Category::Definiteness]
                && e.grams == [gram.clone()]
                && e.placement.is_particle()
                && e.is_overt()
        })?;
        let maker = FormMaker::of(self.cat, self.lang);
        let word = Morphology::particle(&maker, e);
        let morph = GlossedMorph {
            form: e.form.clone(),
            gloss: e.gloss(),
            grammatical: true,
        };
        let token = self.token(word, vec![morph], None);
        let first = e.placement == Placement::ParticleBefore;
        Some((first, Draft::Word(WordClass::Particle, token)))
    }

    /// The classifier for what a concept names.
    fn classifier(&self, concept: &str) -> Option<Draft> {
        let mut kinds = self.lang.grammar.syntax.classifiers.iter();
        let covers = |g: &String| self.is_among(concept, g);
        let kind = kinds.find(|c| c.groups.is_empty() || c.groups.iter().any(covers))?;
        self.plain(WordClass::Classifier, &kind.concept.0, Some("CLF"))
    }

    /// The same, where classifiers have this use.
    fn classifier_with(&self, u: ClassifierUse, concept: &str) -> Option<Draft> {
        let used = self.lang.grammar.syntax.classifies(u);
        self.classifier(concept).filter(|_| used)
    }

    /// The word that joins two nouns, or two clauses: none where they are put
    /// side by side. `None` if the language should have it and does not.
    fn conjunction(&self, nouns: bool) -> Option<Vec<Draft>> {
        let concept = match self.lang.grammar.syntax.pattern(Construction::Joining) {
            Some(Pattern::Juxtaposed) => return Some(Vec::new()),
            Some(Pattern::WithForNouns) if nouns => "with",
            _ => "and",
        };
        let word = self.plain(WordClass::Conjunction, concept, None)?;
        Some(vec![word])
    }

    /// What has a quality in a high degree, with the word for 'very' on the
    /// side where adjectives stand, or said twice.
    fn intensified(&self, quality: Draft, label: PhraseLabel) -> Option<Draft> {
        let syntax = &self.lang.grammar.syntax;
        let (first, word) = match &syntax.degree {
            None => (true, quality.clone()),
            Some(c) => {
                let mut word = self.plain(WordClass::Particle, &c.0, None)?;
                if let Draft::Word(_, token) = &mut word {
                    for m in &mut token.morphs {
                        "very".clone_into(&mut m.gloss);
                    }
                }
                (self.set(Lever::AdjectiveFirst, &[]), word)
            }
        };
        Some(Draft::Phrase(label, ordered(first, word, quality)))
    }

    /// A noun phrase in the first of `cases` the language has.
    fn noun_phrase(&self, np: &Np, cases: &[&str]) -> Option<Draft> {
        if let Some(second) = &np.and {
            let first = Np {
                and: None,
                ..np.clone()
            };
            let mut children = vec![self.noun_phrase(&first, cases)?];
            children.extend(self.conjunction(true)?);
            children.push(self.noun_phrase(second, cases)?);
            return Some(Draft::Phrase(PhraseLabel::Noun, children));
        }
        let term = match &np.head {
            Head::Gap => return Some(Draft::Gap),
            Head::Pronoun(p) => {
                let gender = self.gender(np);
                return self.personal(np, *p, gender.as_ref(), cases);
            }
            Head::Question(t) => {
                return self.pronoun(t.concept(self.choice)?, None, cases, []);
            }
            Head::Noun(t) => t,
        };
        let concept = term.concept(self.choice)?;
        let (lexeme, gloss) = self.lexeme(concept)?;
        let gloss = np.worn.map_or(gloss, |w| w.gloss().to_owned());
        let marked = np.possessor.as_deref().and_then(|p| self.possessor(p));
        let counted = np.number.is_some_and(|n| n > 1)
            && self.lang.grammar.syntax.pattern(Construction::CountedNoun)
                != Some(Pattern::Singular);
        let plural = np.plural || counted;
        let amount = amount(plural, np.number.or(np.amount));
        let article = self.article(np, concept, plural);
        let article = article.filter(|_| np.worn.is_none());
        let free = article.and_then(|g| self.article_word(g));
        // An article that is a word stands apart from the noun.
        let bound = article.filter(|_| free.is_none());
        let spec = self.noun_spec(amount, bound, marked.as_ref(), cases);
        let mut children = self.inflect(
            (lexeme, &gloss),
            np.worn.is_some(),
            WordClass::Noun,
            Host::Noun,
            self.morphology(),
            &spec,
        );
        let mut add = |first: bool, x: Draft| {
            let at = if first { 0 } else { children.len() };
            children.insert(at, x);
        };
        // A classifier does the work of the article that is lacking.
        let alone = np.demonstrative.is_none()
            && np.number.is_none()
            && np.quantifier.is_none()
            && np.possessor.is_none()
            && np.worn.is_none();
        let sorted = np.number.is_some_and(|n| self.counts_with_classifier(n));
        if alone
            && article.is_none()
            && !np.indefinite
            && !plural
            && let Some(c) = self.classifier_with(ClassifierUse::Definite, concept)
        {
            add(self.set(Lever::NumeralFirst, &[]), c);
        }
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
                self.modifier(
                    WordClass::Adjective,
                    concept,
                    lexeme.gender.as_ref(),
                    amount,
                )?,
            );
        }
        if let Some(n) = np.number {
            let niche: &[Niche] = if n <= 2 { &[Niche::LowNumber] } else { &[] };
            let first = self.set(Lever::NumeralFirst, niche);
            add(first, self.number(n, concept)?);
        }
        if let Some(t) = &np.quantifier {
            let word = self.plain(WordClass::Determiner, t.concept(self.choice)?, None)?;
            add(self.set(Lever::NumeralFirst, &[]), word);
        }
        // A pronoun adds nothing to a noun that says whose it is.
        let owner = np.possessor.as_ref().filter(|o| {
            let pronoun = matches!(o.head, Head::Pronoun(_));
            !(pronoun && marked.is_some() && self.set(Lever::ProDrop, &[]))
        });
        if let Some(owner) = owner {
            let niche: &[Niche] = if matches!(owner.head, Head::Pronoun(_)) {
                &[Niche::PronounPossessor]
            } else {
                &[]
            };
            let first = self.set(Lever::GenitiveFirst, niche);
            if !sorted
                && np.demonstrative.is_none()
                && let Some(c) = self.classifier_with(ClassifierUse::Possessed, concept)
            {
                add(first, c);
            }
            let close = self.lang.grammar.syntax.pattern(Construction::Owned)
                == Some(Pattern::Unmarked)
                && self.is_owned(concept);
            let cases = if close {
                Vec::new()
            } else {
                self.said_by(Use::Owner)
            };
            add(first, self.noun_phrase(owner, &cases)?);
        }
        if let Some((first, word)) = free {
            // Beside the same article of the possessor, once is enough.
            let owner = np.possessor.is_some();
            let edge = if first {
                children.first()
            } else {
                children.last()
            };
            let beside = edge.map(Draft::tokens).unwrap_or_default();
            let beside = if first { beside.first() } else { beside.last() };
            let said = beside.is_some_and(|t| word.tokens().first() == Some(t));
            if !(owner && said) {
                let at = if first { 0 } else { children.len() };
                children.insert(at, word);
            }
        }
        if let Some(t) = &np.demonstrative {
            let class = WordClass::Determiner;
            let word = t.concept(self.choice)?;
            let word = self.modifier(class, word, lexeme.gender.as_ref(), amount)?;
            let first = self.set(Lever::DemonstrativeFirst, &[]);
            // A number has its classifier with it already.
            let sort = self.classifier_with(ClassifierUse::Pointed, concept);
            let word = match sort.filter(|_| !sorted) {
                Some(c) => Self::group(PhraseLabel::Noun, vec![word, c]),
                None => word,
            };
            let at = if first { 0 } else { children.len() };
            children.insert(at, word);
        }
        let phrase = Draft::Phrase(PhraseLabel::Noun, children);
        let Some(relative) = &np.relative else {
            return Some(phrase);
        };
        let long: &[Niche] = if np.long { &[Niche::LongModifier] } else { &[] };
        let first = self.set(Lever::RelativeFirst, long);
        let noun = self.referent(np, Context::default());
        let clause = self.sentence(
            relative,
            &[Niche::Subordinate],
            Context {
                modified: Some(&noun),
                before: None,
            },
        )?;
        // The marker stands between the noun and the clause.
        let clause = self.linked(clause, Linker::Relativizer, !first)?;
        Some(Draft::Phrase(
            PhraseLabel::Noun,
            ordered(first, clause, phrase),
        ))
    }

    /// Whether a classifier stands with this number.
    fn counts_with_classifier(&self, n: u32) -> bool {
        let syntax = &self.lang.grammar.syntax;
        syntax.classifies(ClassifierUse::Counted) && self.lang.numerals.compose(n).is_some()
    }

    /// A number, with the classifier for what is counted. Where a language
    /// cannot count so far, there are many.
    fn number(&self, n: u32, counted: &str) -> Option<Draft> {
        let Some(words) = self.lang.numerals.compose(n) else {
            return self.plain(WordClass::Determiner, "many", None);
        };
        let word = |id| {
            let lexeme = self.lang.lexicon.get(id)?;
            let concept = lexeme.concepts.first()?;
            self.plain(WordClass::Numeral, &concept.0, None)
        };
        let mut said: Vec<Draft> = words.into_iter().map(word).collect::<Option<_>>()?;
        said.extend(self.classifier_with(ClassifierUse::Counted, counted));
        Some(Self::group(PhraseLabel::Noun, said))
    }

    /// The cases of an object, by which of them the language marks.
    fn object_cases(&self, np: &Np) -> &'static [&'static str] {
        let pattern = (self.lang.grammar.syntax).pattern(Construction::ObjectMarking);
        // A pronoun has its case whatever it stands for.
        let pronoun = matches!(np.head, Head::Pronoun(_));
        if pronoun || Self::takes_in(pattern, np, self.is_animate(np)) {
            Self::OBJECT
        } else {
            &[]
        }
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
        let (phrase, marked, _) = self.marked(o)?;
        Some((phrase, marked))
    }

    /// The case that marks an oblique phrase, if one does.
    pub(super) fn marked_by(&self, o: &Oblique) -> Option<&'a str> {
        self.marked(o)?.2
    }

    /// The phrase, whether anything marks it, and the case if one does.
    fn marked(&self, o: &Oblique) -> Option<(Draft, bool, Option<&'a str>)> {
        let bare = self.noun_phrase(&o.np, Self::OBJECT)?;
        let words =
            |d: &Draft| -> Vec<Word> { d.tokens().iter().map(|t| t.word.clone()).collect() };
        let has = |case: &&&str| {
            self.value(Category::Case, &[**case])
                .is_some_and(|g| g.0 == **case)
        };
        let cases = o.role.of_case().map(|u| self.said_by(u));
        if let Some(case) = cases.iter().flatten().find(has) {
            let marked = self.noun_phrase(&o.np, &[*case])?;
            // The ending may have worn away altogether.
            let overt = marked
                .tokens()
                .iter()
                .flat_map(|t| &t.morphs)
                .any(|m| m.grammatical && m.gloss.split('.').any(|g| g == *case));
            if overt && words(&marked) != words(&bare) {
                return Some((marked, true, Some(*case)));
            }
        }
        let Some(word) = &o.word else {
            return Some((bare, false, None));
        };
        let concept = word.concept(self.choice)?;
        let old = &self.cat.sentences.old_adpositions;
        let niche = if old.iter().any(|c| c.0 == concept) {
            Niche::OldAdposition
        } else {
            Niche::NewAdposition
        };
        let mut word = self.plain(WordClass::Adposition, concept, None)?;
        if let (Some(sense), Draft::Word(_, token)) = (o.sense, &mut word) {
            for m in &mut token.morphs {
                sense.clone_into(&mut m.gloss);
            }
        }
        let after = self.set(Lever::Postpositions, &[niche]);
        let children = ordered(!after, word, bare);
        Some((Draft::Phrase(PhraseLabel::Adposition, children), true, None))
    }

    /// The verb with its particles and negator.
    fn verb(
        &self,
        c: &Clause,
        niches: &[Niche],
        (subject, object): (&Referent, &[String]),
    ) -> Option<Draft> {
        let concept = c.verb.concept(self.choice)?;
        // A clause without a verb is negated by words alone.
        let by_words = |words: Vec<Draft>| {
            if c.negative {
                self.negated(words, Some(self.negator()?), niches)
            } else {
                Some(words)
            }
        };
        match c.link {
            Link::Nothing if c.negative => {
                let words = by_words(Vec::new())?;
                return Some(Self::group(PhraseLabel::VerbGroup, words));
            }
            Link::Nothing => return Some(Draft::Dropped),
            Link::Word => {
                let copula = self.plain(WordClass::Particle, concept, Some("COP"))?;
                return Some(Self::group(PhraseLabel::VerbGroup, by_words(vec![copula])?));
            }
            Link::Verb | Link::Quality | Link::CopularVerb => {}
        }
        let (lexeme, gloss) = self.lexeme(concept)?;
        let causes = c.caused || c.paired == Some(Paired::Causative);
        let caused = if causes {
            Some(self.causative(lexeme)?)
        } else {
            None
        };
        let gloss = match &c.auxiliary {
            Some(gram) => gram.0.clone(),
            None if causes => format!("{gloss}.CAUS"),
            None if c.link == Link::Quality => format!("be.{gloss}"),
            None if c.link == Link::CopularVerb => "COP".to_owned(),
            None => gloss,
        };
        let lexeme = caused.as_ref().unwrap_or(lexeme);
        let form = |negative: bool| {
            let spec = self.verb_spec(c, (subject, object), negative);
            self.inflect(
                (lexeme, &gloss),
                c.auxiliary.is_some() || c.link == Link::CopularVerb,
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
            let glossed = |v: &[Draft], gloss: &str| {
                let tokens = v.iter().flat_map(Draft::tokens);
                let mut morphs = tokens.flat_map(|t| &t.morphs);
                morphs.any(|m| m.gloss.split(['.', '\\']).any(|g| g == gloss))
            };
            let plain = form(false);
            let marked = glossed(&words, "NEG") || glossed(&plain, "AFF");
            // Without a negative form of the verb, the word for 'not'.
            let first = if said(&words) == said(&plain) || !marked {
                Some(self.negator()?)
            } else {
                None
            };
            words = self.negated(words, first, niches)?;
        }
        Some(Self::group(PhraseLabel::VerbGroup, words))
    }

    /// The word that negates.
    fn negator(&self) -> Option<Draft> {
        let word = self.lang.grammar.syntax.negator.as_ref();
        let word = word.map_or("not", |c| &c.0);
        self.plain(WordClass::Particle, word, Some("NEG"))
    }

    /// Words with the negator, if it is said, on its side of them. Where
    /// negation has two parts, the second stands on the other side.
    fn negated(
        &self,
        words: Vec<Draft>,
        first: Option<Draft>,
        niches: &[Niche],
    ) -> Option<Vec<Draft>> {
        let second = match &self.lang.grammar.syntax.second_negator {
            Some(c) => Some(self.plain(WordClass::Particle, &c.0, Some("NEG"))?),
            None => None,
        };
        let (left, right) = if self.set(Lever::NegationBeforeVerb, niches) {
            (first, second)
        } else {
            (second, first)
        };
        Some(left.into_iter().chain(words).chain(right).collect())
    }

    /// A verb with the causative affix. It has no entry of its own.
    fn causative(&self, verb: &Lexeme) -> Option<Lexeme> {
        let affix = self.lang.formation.affix(AffixUse::Causative)?;
        let maker = FormMaker::of(self.cat, self.lang);
        let form = derive(&maker, affix, &verb.form).unwrap_or_else(|| verb.form.clone());
        Some(Lexeme {
            id: LexemeId(u32::MAX),
            form,
            ..verb.clone()
        })
    }

    /// What a category of the verb is used for in a clause, where the data
    /// say by which value.
    const fn use_of(&self, category: Category, c: &Clause) -> Option<Use> {
        Some(match category {
            Category::Tense => match c.tense {
                Time::Remote => Use::Remote,
                Time::Recent => Use::Recent,
                Time::Past => Use::Past,
                Time::Present => Use::Present,
                Time::Future => Use::Future,
            },
            Category::Aspect => match (c.aspect, c.tense) {
                (Course::Completed, Time::Past | Time::Recent | Time::Remote) => Use::Completed,
                (Course::Completed | Course::Ongoing, _) => Use::Lasting,
                (Course::Underway, _) => Use::Underway,
                (Course::Habitual, _) => Use::Habitual,
            },
            Category::Mood => match c.stance {
                Stance::Stated => Use::Stated,
                Stance::Wanted => Use::Wanted,
                Stance::Wished => Use::Wished,
                Stance::Unreal => Use::Unreal,
            },
            Category::Evidentiality => match self.evidence {
                Evidence::Seen => Use::Seen,
                Evidence::Unseen => Use::Unseen,
                Evidence::Inferred => Use::Inferred,
                Evidence::Reported => Use::Reported,
            },
            _ => return None,
        })
    }

    fn verb_spec(
        &self,
        c: &Clause,
        (subject, object): (&Referent, &[String]),
        negative: bool,
    ) -> Vec<(Category, Gram)> {
        let object: Vec<&str> = object.iter().map(String::as_str).collect();
        let agreement = self.agreement(subject);
        let agreement: Vec<&str> = agreement.iter().map(String::as_str).collect();
        let gender: Vec<&str> = subject.gender.iter().map(|g| g.0.as_str()).collect();
        let befalls = c.paired == Some(Paired::Anticausative);
        // A bare verb has no ending but those that change what it says.
        let bare = c.bare && c.form.is_none();
        let kept = |s: Category| match s {
            Category::Negation => negative,
            Category::Voice => c.voice.is_some() || befalls,
            _ => false,
        };
        let form: Vec<&str> = c.form.into_iter().collect();
        let modal = c.modal.and_then(|m| self.lang.grammar.modal(m));
        let modal: Vec<&str> = modal.iter().map(|g| g.0.as_str()).collect();
        self.morphology()
            .host_categories(Host::Verb)
            .iter()
            .filter(|s| !bare || kept(s.category))
            .filter_map(|s| {
                let used = self.use_of(s.category, c).map(|u| self.said_by(u));
                let wanted: &[&str] = match s.category {
                    _ if let Some(by) = &used => by,
                    Category::Agreement => &agreement,
                    Category::ObjectAgreement => &object,
                    Category::VerbGender => &gender[..],
                    Category::Modality => &modal[..],
                    Category::Voice => match c.voice {
                        Some(VoiceKind::Passive) => &["PASS"],
                        Some(VoiceKind::Antipassive) => &["ANTIP"],
                        Some(VoiceKind::Reflexive) => &["REFL"],
                        Some(VoiceKind::Reciprocal) => &["RECP"],
                        None if befalls => &["PASS"],
                        None => &[],
                    },
                    Category::Form => &form[..],
                    Category::Negation if negative => &["NEG"],
                    Category::Interrogative if c.question.is_some() => &["Q"],
                    _ => &[],
                };
                Some((s.category, self.value(s.category, wanted)?))
            })
            .collect()
    }

    /// A clause with the language's word for clauses of this kind, if it has
    /// one, before or after it.
    fn linked(&self, clause: Draft, l: Linker, before: bool) -> Option<Draft> {
        let Some(c) = self.lang.grammar.syntax.linker(l) else {
            return Some(clause);
        };
        // 'When' means what it says.
        let gram = (c.0 != "when").then(|| l.gloss());
        let word = self.plain(WordClass::Complementizer, &c.0, gram)?;
        Some(self.introduced(clause, Some(word), before))
    }

    /// A clause and those joined to it.
    fn sentence(&self, c: &Clause, niches: &[Niche], context: Context<'_>) -> Option<Draft> {
        // A condition or a time comes first, and the subject may be its own.
        let first = c.when.as_ref().or(c.condition.as_ref());
        let first = first.map(|c| self.referent(&c.subject, context));
        let context = first.as_ref().map_or(context, |s| context.after(s));
        // Whom a later 'she' stands for, whatever becomes of the subject here.
        let subject = self.referent(&c.subject, context);
        let after = context.after(&subject);
        let subordinate = Context::default().after(&subject);
        let mut c = self.reworded(c);
        self.linked_to_predicate(&mut c);
        let c = &c;
        let mut out = self.clause(c, niches, context, subordinate)?;
        if let Some(np) = &c.frame {
            let frame = self.noun_phrase(np, &[])?;
            out = Draft::Phrase(PhraseLabel::Complementizer, vec![frame, out]);
        }
        if let Some(next) = &c.next {
            let next = self.sentence(next, niches, after)?;
            out = Draft::Phrase(PhraseLabel::Sentence, vec![out, next]);
        }
        if let Some(second) = &c.and {
            let mut children = vec![out];
            children.extend(self.conjunction(false)?);
            children.push(self.sentence(second, niches, after)?);
            out = Draft::Phrase(PhraseLabel::Sentence, children);
        }
        // The conjunction ends its clause where verbs and adpositions end
        // their phrases, and such a clause comes first, as a condition does
        // everywhere (WALS 94A; Diessel 2001).
        let last = self.set(Lever::VerbFinal, &[]) && self.set(Lever::Postpositions, &[]);
        for (word, clause, first) in [("because", &c.because, last), ("if", &c.condition, true)] {
            if let Some(clause) = clause {
                let clause = self.sentence(clause, &[Niche::Subordinate], subordinate)?;
                let word = self.plain(WordClass::Complementizer, word, None)?;
                let clause = self.introduced(clause, Some(word), !last);
                out = Draft::Phrase(PhraseLabel::Sentence, ordered(first, clause, out));
            }
        }
        if let Some(purpose) = &c.purpose {
            let pattern = self.lang.grammar.syntax.pattern(Construction::Purpose);
            let inner = self.dependent((**purpose).clone(), pattern);
            let clause = self.sentence(&inner, &[Niche::Subordinate], subordinate)?;
            let clause = if inner.stance == Stance::Wanted {
                self.linked(clause, Linker::Purpose, !last)?
            } else {
                clause
            };
            out = Draft::Phrase(PhraseLabel::Sentence, ordered(last, clause, out));
        }
        if let Some(when) = &c.when {
            let clause = self.sentence(when, &[Niche::Subordinate], subordinate)?;
            let clause = self.linked(clause, Linker::Temporal, !last)?;
            out = Draft::Phrase(PhraseLabel::Sentence, vec![clause, out]);
        }
        Some(out)
    }

    /// A clause without those joined to it. `within` is what one that depends
    /// on it knows.
    fn clause(
        &self,
        c: &Clause,
        niches: &[Niche],
        context: Context<'_>,
        within: Context<'_>,
    ) -> Option<Draft> {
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
        if c.command && c.negative {
            here.push(Niche::Prohibition);
        }
        let node = self.lang.grammar.syntax.clause_among(&here);
        let verb_final = self.set(Lever::VerbFinal, &here);

        let subject_cases: &[&str] = if Self::is_transitive(c) {
            &["ERG"]
        } else {
            &[]
        };
        let mut pro_niches = here.clone();
        if c.subject.same {
            pro_niches.push(Niche::SameSubject);
        }
        // What the pronoun says beyond the person is worth saying.
        let telling = c.subject.inclusive || c.subject.polite || c.subject.number.is_some();
        let left_out = is_pronoun(&c.subject) && !telling && self.set(Lever::ProDrop, &pro_niches);
        let who = self.referent(&c.subject, context);
        let subject = match c.subject.head {
            _ if c.subject.unsaid || left_out => Draft::Dropped,
            Head::Pronoun(p) if c.subject.and.is_none() => {
                self.personal(&c.subject, p, who.gender.as_ref(), subject_cases)?
            }
            _ => self.noun_phrase(&c.subject, subject_cases)?,
        };
        let indexed = self.object_values(c, context);
        let mut parts = Parts {
            subject,
            verb: self.verb(c, &here, (&who, &indexed))?,
            object: None,
            bare_recipient: None,
            adjuncts: Vec::new(),
            moved: Vec::new(),
        };
        if let Some(np) = &c.object {
            if !self.is_said_by_verb(c, np, &indexed) {
                parts.object = Some(self.noun_phrase(np, self.object_cases(np))?);
            }
        } else if let Some(np) = &c.noun {
            parts.object = Some(self.noun_phrase(np, &[])?);
        } else if let Some(t) = &c.adjective {
            let concept = t.concept(self.choice)?;
            let amount = amount(who.person.is_plural(), who.count);
            let class = WordClass::Adjective;
            let mut quality = self.modifier(class, concept, who.gender.as_ref(), amount)?;
            if c.degree.is_some() {
                quality = self.intensified(quality, PhraseLabel::Noun)?;
            }
            parts.object = Some(quality);
        }
        if c.degree.is_some() && c.link == Link::Quality {
            let verb = std::mem::replace(&mut parts.verb, Draft::Dropped);
            parts.verb = self.intensified(verb, PhraseLabel::VerbGroup)?;
        }
        for o in &c.obliques {
            let (phrase, _) = self.oblique(o)?;
            if o.role == ObliqueRole::SecondObject {
                parts.bare_recipient = Some(phrase);
            } else {
                parts.adjuncts.push(phrase);
            }
        }
        let mut last = None;
        if let Some(that) = &c.that {
            let clause = self.sentence(that, &[Niche::Subordinate], within)?;
            // The marker stands on the side of the verb.
            let clause = if that.bare {
                clause
            } else {
                self.linked(clause, Linker::Complementizer, !verb_final)?
            };
            // After the verb, a clause comes last of all, past the subject.
            if verb_final {
                parts.object = Some(clause);
            } else {
                last = Some(clause);
            }
        }

        // A gap is silent wherever it is, and so is a copula left out:
        // neither moves.
        let gap = matches!(parts.object, Some(Draft::Gap));
        for role in traces(&node) {
            let there = match role {
                Role::Object => parts.object.is_some() && !gap,
                Role::Verb => !matches!(parts.verb, Draft::Dropped),
                Role::Subject => true,
            };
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
        let focus = self.lang.grammar.syntax.pattern(Construction::Focus);
        if focus == Some(Pattern::Fronted)
            && let Some(part) = c.focus
        {
            let role = match part {
                FocusPart::Subject => Role::Subject,
                FocusPart::Object => Role::Object,
            };
            out = out.front(role, self.next_movement());
        }
        if c.question == Some(QuestionKind::Polar) {
            out = self.polar(out, &here);
        }
        Some(out)
    }

    /// Whether an object is a pronoun that is left out, since the verb says as
    /// much as it does.
    fn is_said_by_verb(&self, c: &Clause, np: &Np, indexed: &[String]) -> bool {
        let telling = np.inclusive || np.polite || np.number.is_some() || np.and.is_some();
        // The verb does not tell the gender that the pronoun does.
        let gender = self.morphology().system(Category::PronounGender).is_some();
        let plain = match np.head {
            Head::Pronoun(p) => !telling && !(gender && p == Person::Sg3),
            _ => false,
        };
        let wanted: Vec<&str> = indexed.iter().map(String::as_str).collect();
        let category = Category::ObjectAgreement;
        // A second object is the one that the verb agrees with.
        let bare = |o: &Oblique| o.role == ObliqueRole::SecondObject;
        plain
            && c.focus != Some(FocusPart::Object)
            && !c.obliques.iter().any(bare)
            && self.set(Lever::ProDrop, &[])
            && self.value(category, &wanted).is_some_and(|g| {
                wanted.contains(&g.0.as_str()) && self.morphology().is_heard(category, &g)
            })
    }

    /// Whether the subject of a clause is one that acts on something. An
    /// auxiliary, and 'begin', leave that to the verb that depends on them;
    /// what somebody wants or says is an object.
    fn is_transitive(c: &Clause) -> bool {
        match &c.that {
            Some(inner) if c.auxiliary.is_some() || c.verb == Term::of("begin") => {
                Self::is_transitive(inner)
            }
            Some(_) => true,
            None => c.object.is_some(),
        }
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
                None if *role == Role::Object => parts.object.take(),
                None => None,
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
