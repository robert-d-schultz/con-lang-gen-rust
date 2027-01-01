//! Meanings that languages put in different ways, reworded as plain clauses
//! by the patterns of a language's constructions.

use super::build::Speaker;
use super::catalogue::{
    Clause, Course, Degree, FocusPart, Head, Link, Np, Oblique, ObliqueRole, Paired, Person,
    Stance, Term, Time, VoiceKind, Worn,
};
use crate::grammar::construction::{Construction, Pattern};
use crate::grammar::functions::Reference;
use crate::grammar::terms::Category;
use crate::lexicon::catalogue::{AffixUse, ComesFrom, ConceptId, Gram};

impl Speaker<'_> {
    pub(super) fn pattern(&self, c: Construction) -> Option<Pattern> {
        self.lang.grammar.syntax.pattern(c)
    }

    fn has(&self, category: Category, gram: &str) -> bool {
        self.morphology().has(category, &Gram(gram.to_owned()))
    }

    /// The clause as this language would put it.
    pub(super) fn reworded(&self, c: &Clause) -> Clause {
        let mut c = c.clone();
        self.address(&mut c);
        self.giving(&mut c);
        self.pair(&mut c);
        self.voice(&mut c);
        self.acting_on_oneself(&mut c);
        self.comparison(&mut c);
        self.excess(&mut c);
        self.possession(&mut c);
        self.existence(&mut c);
        self.causation(&mut c);
        self.command(&mut c);
        self.modality(&mut c);
        self.wanting(&mut c);
        self.chain(&mut c);
        self.cleft(&mut c);
        self.owned(&mut c);
        c
    }

    /// What something is like may be said with the adjective as a verb, and
    /// what it is with another copula than `be`, or with none.
    pub(super) fn linked_to_predicate(&self, c: &mut Clause) {
        if c.verb != Term::of("be") || (c.adjective.is_none() && c.noun.is_none()) {
            return;
        }
        let common = &self.cat.sentences.common_adjectives;
        let is_common = |t: &Term| {
            let concept = t.concept(self.choice);
            common.iter().any(|x| Some(x.0.as_str()) == concept)
        };
        let as_verb = |t: &mut Term| match self.pattern(Construction::Quality) {
            Some(Pattern::AsVerb) => true,
            Some(Pattern::SomeAsVerbs) => !is_common(t),
            _ => false,
        };
        if let Some(quality) = c.adjective.take_if(as_verb) {
            c.verb = quality;
            c.link = Link::Quality;
            return;
        }
        let finite = !c.bare && c.form.is_none();
        let copula = self.lang.grammar.copula(finite && c.tense == Time::Present);
        c.link = match copula {
            // Only a verb has forms that are not finite.
            _ if !finite && !copula.as_ref().is_some_and(|x| x.verb) => Link::Verb,
            None => Link::Nothing,
            Some(x) => {
                c.verb = Term::of(&x.concept.0);
                match x.verb {
                    true if c.verb == Term::of("be") => Link::Verb,
                    true => Link::CopularVerb,
                    false => Link::Word,
                }
            }
        };
    }

    /// The one spoken to with respect is many, or somebody else, or gets a
    /// title.
    fn address(&self, c: &mut Clause) {
        let head = match self.pattern(Construction::Address) {
            Some(Pattern::PluralYou) => Head::Pronoun(Person::Pl2),
            Some(Pattern::PoliteThey) => Head::Pronoun(Person::Pl3),
            Some(Pattern::Title) => Head::Noun(Term::of("lord")),
            _ => return,
        };
        for np in [Some(&mut c.subject), c.object.as_mut()]
            .into_iter()
            .flatten()
        {
            if np.polite {
                np.head = head.clone();
                np.reference = Some(Reference::Unique);
            }
        }
    }

    /// Who gets something is marked by the dative or, without one, as the goal
    /// of a movement is; or is an object beside the other; or is the object,
    /// and gets it 'with' the thing.
    fn giving(&self, c: &mut Clause) {
        let mut all = c.obliques.iter();
        let Some(at) = all.position(|o| o.role == ObliqueRole::Recipient) else {
            return;
        };
        match self.pattern(Construction::Giving) {
            Some(Pattern::TwoObjects) => c.obliques[at].role = ObliqueRole::SecondObject,
            Some(Pattern::RecipientAsObject) if c.object.is_some() => {
                let recipient = c.obliques.remove(at).np;
                if let Some(thing) = c.object.replace(recipient) {
                    c.obliques.push(Oblique {
                        role: ObliqueRole::Instrument,
                        word: Some(Term::of("with")),
                        sense: None,
                        np: thing,
                    });
                }
            }
            _ => c.obliques[at].word = Some(Term::of("at")),
        }
    }

    /// A verb that is said both of what happens to a thing and of who brings it
    /// about has a mark in one of the two uses, or gives way to another verb.
    fn pair(&self, c: &mut Clause) {
        let Some(id) = c.verb.concept(self.choice) else {
            return;
        };
        let words = &self.cat.lexicon;
        let concept = words.concept(&ConceptId(id.to_owned()));
        let Some(from) = concept.and_then(|c| c.comes_from) else {
            return;
        };
        // The passive is made of the verb that has an object.
        let acts = c.object.is_some();
        let affix = self.lang.formation.affix(AffixUse::Causative).is_some();
        let pattern = self.pattern(Construction::VerbPairs);
        match pattern {
            Some(Pattern::Causative) if acts && affix => c.paired = Some(Paired::Causative),
            // What comes of itself has no mark there either.
            Some(Pattern::Anticausative) if from == ComesFrom::Inside && acts && affix => {
                c.paired = Some(Paired::Causative);
            }
            Some(Pattern::Anticausative) if from == ComesFrom::Outside && !acts => {
                c.paired = Some(Paired::Anticausative);
            }
            Some(Pattern::TwoRoots) if acts => {
                let partner = words
                    .partner(id)
                    .filter(|p| self.lang.lexicon.for_concept(&p.id.0).is_some());
                if let Some(partner) = partner {
                    c.verb = Term::of(&partner.id.0);
                }
            }
            _ => {}
        }
    }

    /// Without a passive, someone unnamed does it.
    fn voice(&self, c: &mut Clause) {
        match c.voice {
            Some(VoiceKind::Passive) => {
                if self.has(Category::Voice, "PASS") {
                    if let Some(patient) = c.object.take() {
                        c.subject = patient;
                    }
                } else {
                    c.subject = Np::of(Head::Pronoun(Person::Pl3));
                    c.voice = None;
                }
            }
            Some(VoiceKind::Antipassive) => c.object = None,
            Some(VoiceKind::Reflexive | VoiceKind::Reciprocal) | None => {}
        }
    }

    /// What somebody does to themselves, and two do to each other: with a form
    /// of the verb, or a noun for the one acted on.
    fn acting_on_oneself(&self, c: &mut Clause) {
        let worn = |concept: &str, worn| Np {
            worn: Some(worn),
            ..Np::of(Head::Noun(Term::of(concept)))
        };
        if std::mem::take(&mut c.reciprocal) {
            match self.pattern(Construction::Reciprocal) {
                Some(Pattern::OnVerb) => c.voice = Some(VoiceKind::Reciprocal),
                Some(Pattern::AsReflexive) => c.reflexive = true,
                Some(Pattern::TwoClauses) if c.subject.and.is_some() => {
                    if let Some(second) = c.subject.and.take() {
                        c.and = Some(Box::new(Clause {
                            object: Some(c.subject.clone()),
                            tense: c.tense,
                            aspect: c.aspect,
                            ..Clause::of((*second).clone(), c.verb.clone())
                        }));
                        c.object = Some(*second);
                    }
                }
                _ => c.object = Some(worn("other", Worn::EachOther)),
            }
        }
        if !std::mem::take(&mut c.reflexive) {
            return;
        }
        let word = self.lang.grammar.syntax.reflexive.as_ref();
        c.object = match (self.pattern(Construction::Reflexive), word) {
            (Some(Pattern::OwnWord), Some(word)) => Some(worn(&word.0, Worn::Oneself)),
            (Some(Pattern::PossessedNoun), Some(word)) => {
                let person = Self::person(&c.subject, None);
                Some(Np {
                    plural: person.is_plural(),
                    possessor: Some(Box::new(Np {
                        same: true,
                        ..Np::of(Head::Pronoun(person))
                    })),
                    ..Np::of(Head::Noun(Term::of(&word.0)))
                })
            }
            _ => {
                c.voice = Some(VoiceKind::Reflexive);
                None
            }
        };
    }

    fn comparison(&self, c: &mut Clause) {
        let Some(than) = c.than.take() else { return };
        let oblique = |np: Np, word: &str, sense| Oblique {
            role: ObliqueRole::Source,
            word: Some(Term::of(word)),
            sense,
            np,
        };
        let next = |subject: Np, verb: &str| Clause {
            tense: c.tense,
            aspect: c.aspect,
            ..Clause::of(subject, Term::of(verb))
        };
        match self.pattern(Construction::Comparison) {
            Some(Pattern::Exceed) => {
                let subject = Np::unsaid(Self::person(&c.subject, None));
                c.next = Some(Box::new(Clause {
                    object: Some(than),
                    ..next(subject, "win")
                }));
            }
            Some(Pattern::Contrast) => {
                c.next = Some(Box::new(Clause {
                    adjective: c.adjective.clone(),
                    negative: true,
                    ..next(than, "be")
                }));
            }
            Some(Pattern::ThanWord) => {
                let mut standard = oblique(than, "what", Some("than"));
                standard.role = ObliqueRole::Unmarked;
                c.obliques.push(standard);
            }
            _ => c.obliques.push(oblique(than, "at", None)),
        }
    }

    /// Too cold is as good as very cold, or 'is cold, exceeds'.
    fn excess(&self, c: &mut Clause) {
        if c.degree != Some(Degree::TooMuch) {
            return;
        }
        if self.pattern(Construction::Excess) == Some(Pattern::Exceed) {
            c.degree = None;
            let subject = Np::unsaid(Self::person(&c.subject, None));
            c.next = Some(Box::new(Clause {
                tense: c.tense,
                aspect: c.aspect,
                ..Clause::of(subject, Term::of("win"))
            }));
        } else {
            c.degree = Some(Degree::Very);
        }
    }

    /// Whether a concept is one of those that are somebody's by nature.
    pub(super) fn is_owned(&self, concept: &str) -> bool {
        let info = (self.cat.lexicon).concept(&ConceptId(concept.to_owned()));
        info.is_some_and(|c| self.cat.grammar.owned.holds(c))
    }

    /// Kin and parts of the body get a possessor if they must have one: one
    /// not named, if the meaning has none.
    fn owned(&self, c: &mut Clause) {
        if self.pattern(Construction::Owned) != Some(Pattern::MustHave) {
            return;
        }
        let nps = [&mut c.object, &mut c.noun, &mut c.than, &mut c.frame];
        let nps = nps.into_iter().flatten().chain([&mut c.subject]);
        for np in nps.chain(c.obliques.iter_mut().map(|o| &mut o.np)) {
            self.give_owner(np);
        }
    }

    fn give_owner(&self, np: &mut Np) {
        let owned = match &np.head {
            Head::Noun(t) => (t.concept(self.choice)).is_some_and(|c| self.is_owned(c)),
            _ => false,
        };
        if let Some(owner) = &mut np.possessor {
            self.give_owner(owner);
        } else if owned && np.worn.is_none() {
            np.possessor = Some(Box::new(Np::of(Head::Pronoun(Person::Sg3))));
        }
        if let Some(second) = &mut np.and {
            self.give_owner(second);
        }
    }

    fn possession(&self, c: &mut Clause) {
        if c.verb != Term::of("have") || !matches!(c.subject.head, Head::Noun(_) | Head::Pronoun(_))
        {
            return;
        }
        let pattern = self.pattern(Construction::Possession);
        if matches!(pattern, None | Some(Pattern::Have)) {
            return;
        }
        let Some(thing) = c.object.take() else { return };
        c.verb = Term::of("be");
        if pattern == Some(Pattern::WithPossessed) {
            c.obliques.push(Oblique {
                role: ObliqueRole::Companion,
                word: Some(Term::of("with")),
                sense: None,
                np: thing,
            });
            return;
        }
        let owner = std::mem::replace(&mut c.subject, thing);
        match pattern {
            Some(Pattern::PossessorOf) => c.subject.possessor = Some(Box::new(owner)),
            Some(Pattern::PossessorTopic) => c.frame = Some(owner),
            _ => c.obliques.push(Oblique {
                role: ObliqueRole::Possessor,
                word: Some(Term::of("at")),
                sense: None,
                np: owner,
            }),
        }
    }

    fn existence(&self, c: &mut Clause) {
        if !std::mem::take(&mut c.exists) {
            return;
        }
        match self.pattern(Construction::Existence) {
            Some(Pattern::Have) => {
                let nobody = Np::unsaid(Person::Sg3);
                c.object = Some(std::mem::replace(&mut c.subject, nobody));
                c.verb = Term::of("have");
            }
            Some(Pattern::Posture) => c.verb = Term::of("sit"),
            _ => c.verb = Term::of("be"),
        }
    }

    /// With the causative affix if the language has one, and otherwise with
    /// 'make'.
    fn causation(&self, c: &mut Clause) {
        let Some(causer) = c.causer.take() else {
            return;
        };
        let affix = self.lang.formation.affix(AffixUse::Causative);
        if affix.is_some() && c.object.is_none() {
            c.object = Some(std::mem::replace(&mut c.subject, causer));
            c.caused = true;
            return;
        }
        let outer = Clause {
            tense: c.tense,
            aspect: c.aspect,
            negative: std::mem::take(&mut c.negative),
            ..Clause::of(causer, Term::of("make"))
        };
        let inner = std::mem::replace(c, outer);
        c.that = Some(Box::new(inner));
    }

    fn command(&self, c: &mut Clause) {
        if !c.command {
            return;
        }
        let statement = Some(Pattern::NegatedStatement);
        let pattern = self.pattern(Construction::Prohibition);
        c.tense = Time::Present;
        if c.negative && pattern == Some(Pattern::OwnForm) {
            c.negative = false;
            c.form = Some("PROH");
        } else if self.has(Category::Form, "IMP") && !(c.negative && pattern == statement) {
            c.form = Some("IMP");
        }
        // The one spoken to is named only in a statement.
        c.subject.unsaid = c.form.is_some() || !c.negative;
    }

    fn wanting(&self, c: &mut Clause) {
        let Some(inner) = c.to.take() else { return };
        let pattern = self.pattern(Construction::Wanting);
        c.that = Some(Box::new(self.dependent(*inner, pattern)));
    }

    /// With an auxiliary, if that is how the language says it: the verb of
    /// what is possible or necessary then depends on it. A verb that has a
    /// form for it is left as it is, and so is what the language has no
    /// marker for.
    fn modality(&self, c: &mut Clause) {
        let grammar = &self.lang.grammar;
        let Some(gram) = c.modal.and_then(|m| grammar.modal(m)) else {
            return;
        };
        let mut all = grammar.syntax.modals.iter();
        let Some(auxiliary) = all.find(|a| a.gram == *gram) else {
            return;
        };
        let outer = Clause {
            tense: c.tense,
            aspect: Course::Ongoing,
            negative: std::mem::take(&mut c.negative),
            question: c.question.take(),
            condition: c.condition.take(),
            when: c.when.take(),
            because: c.because.take(),
            auxiliary: Some(gram.clone()),
            ..Clause::of(c.subject.clone(), Term::of(&auxiliary.concept.0))
        };
        let mut inner = std::mem::replace(c, outer);
        inner.modal = None;
        // Its subject is said but once, so it takes no clause of its own.
        let pattern = match self.pattern(Construction::Wanting) {
            Some(Pattern::VerbalNoun) => Pattern::VerbalNoun,
            _ => Pattern::BareVerb,
        };
        c.that = Some(Box::new(self.dependent(inner, Some(pattern))));
    }

    /// A clause about what its subject means to do.
    pub(super) fn dependent(&self, mut inner: Clause, pattern: Option<Pattern>) -> Clause {
        if pattern == Some(Pattern::Clause) {
            inner.stance = Stance::Wanted;
            return inner;
        }
        inner.subject.unsaid = true;
        inner.bare = true;
        if pattern == Some(Pattern::VerbalNoun) {
            inner.form = Some("VN");
        }
        inner
    }

    fn chain(&self, c: &mut Clause) {
        let Some(mut then) = c.then.take() else {
            return;
        };
        match self.pattern(Construction::Chaining) {
            Some(Pattern::Converb) => c.form = Some("PTCP"),
            Some(Pattern::Serial) => {}
            _ => {
                c.and = Some(then);
                return;
            }
        }
        then.subject.unsaid = true;
        c.next = Some(then);
    }

    /// 'It is the wolf that the man killed.'
    fn cleft(&self, c: &mut Clause) {
        if self.pattern(Construction::Focus) != Some(Pattern::Cleft) {
            return;
        }
        let place = match c.focus {
            Some(FocusPart::Object) => c.object.as_mut(),
            Some(FocusPart::Subject) => Some(&mut c.subject),
            None => None,
        };
        let Some(place) = place else { return };
        let mut focus = std::mem::replace(place, Np::of(Head::Gap));
        c.focus = None;
        let outer = Clause {
            tense: Time::Present,
            aspect: Course::Ongoing,
            ..Clause::of(Np::unsaid(Person::Sg3), Term::of("be"))
        };
        let inner = std::mem::replace(c, outer);
        focus.relative = Some(Box::new(inner));
        c.noun = Some(focus);
    }
}
