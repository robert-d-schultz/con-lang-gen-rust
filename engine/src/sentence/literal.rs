//! Literal translations: English that follows a language's own construction
//! where the free translation does not, as linguists add after "lit.".
//!
//! Both renderings of a clause come from here, one of the meaning and one of
//! what the language makes of it. Only if they differ is there anything to
//! add, so what a language merely orders or marks in its own way, which the
//! glosses show, gives no literal translation.

use super::build::Speaker;
use super::catalogue::{
    Clause, Degree, FocusPart, Head, Np, Oblique, ObliqueRole, Person, Term, Time, VoiceKind,
};
use crate::grammar::construction::{Construction, Pattern};
use crate::lexicon::catalogue::ConceptId;

/// What English needs to know of a subject.
#[derive(Clone, Copy)]
struct Agreement {
    person: Person,
    /// The pronoun that would stand for it.
    pronoun: &'static str,
}

/// The form an English verb takes in its clause.
#[derive(Clone, Copy, PartialEq, Eq)]
enum VerbForm {
    Finite,
    Bare,
    Participle,
}

/// Puts one sentence into English word by word.
struct Renderer<'a> {
    speaker: &'a Speaker<'a>,
    /// The free translation, for what the meaning leaves open: the gender of
    /// a pronoun, and whether a noun is a mass.
    free: &'a str,
    /// Whether to follow the language, not English.
    literal: bool,
}

const fn subject_form(p: Person, third: &'static str) -> &'static str {
    match p {
        Person::Sg1 => "I",
        Person::Sg2 | Person::Pl2 => "you",
        Person::Sg3 => third,
        Person::Pl1 => "we",
        Person::Pl3 => "they",
    }
}

fn object_form(subject: &str) -> &str {
    match subject {
        "I" => "me",
        "he" => "him",
        "she" => "her",
        "we" => "us",
        "they" => "them",
        other => other,
    }
}

fn possessive_form(subject: &str) -> &str {
    match subject {
        "I" => "my",
        "you" => "your",
        "he" => "his",
        "she" => "her",
        "we" => "our",
        "they" => "their",
        _ => "its",
    }
}

fn reflexive_form(subject: &str) -> &str {
    match subject {
        "I" => "myself",
        "you" => "yourself",
        "he" => "himself",
        "she" => "herself",
        "we" => "ourselves",
        "they" => "themselves",
        _ => "itself",
    }
}

fn article(next: &str) -> &'static str {
    if next.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

fn numeral(n: u32) -> String {
    match n {
        1 => "one".to_owned(),
        2 => "two".to_owned(),
        3 => "three".to_owned(),
        n => n.to_string(),
    }
}

/// Joins what there is with spaces.
fn joined(parts: impl IntoIterator<Item = String>) -> String {
    let parts: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    parts.join(" ")
}

impl Speaker<'_> {
    /// The literal translation of a clause whose free one is `free`, if the
    /// language puts the matter in another way than English does.
    pub fn literal(&self, clause: &Clause, free: &str) -> Option<String> {
        let render = |literal| {
            let renderer = Renderer {
                speaker: self,
                free,
                literal,
            };
            renderer.sentence(clause, None, VerbForm::Finite)
        };
        let (literal, plain) = (render(true)?, render(false)?);
        if literal == plain {
            return None;
        }
        let mut letters = literal.chars();
        let first = letters.next()?.to_uppercase();
        let end = free
            .chars()
            .rev()
            .find(|c| matches!(c, '.' | '?' | '!'))
            .unwrap_or('.');
        Some(first.chain(letters).chain([end]).collect())
    }
}

impl Renderer<'_> {
    /// A word of the free translation, whatever stands beside it.
    fn mentions(&self, word: &str) -> bool {
        self.free
            .split(|c: char| !c.is_alphabetic())
            .any(|w| w.eq_ignore_ascii_case(word))
    }

    fn word(&self, t: &Term, form: &str) -> Option<String> {
        let id = ConceptId(t.concept(self.speaker.choice)?.to_owned());
        let cat = self.speaker.cat;
        cat.sentences.english_form(&cat.lexicon, &id, form).ok()
    }

    /// The clause as the language puts it, but for what English puts so too.
    fn put(&self, clause: &Clause) -> Clause {
        let mut c = clause.clone();
        if !self.literal {
            c.subject.unsaid |= c.command;
            return c;
        }
        let pattern = |c| self.speaker.pattern(c);
        // English compares with a word for 'than' and has clefts as well.
        let than = c
            .than
            .take_if(|_| pattern(Construction::Comparison) == Some(Pattern::ThanWord));
        let focus = c.focus.take();
        let exists = c.exists;
        // It has words for oneself and each other, too, and that a language
        // has a form of the verb for them the glosses show.
        let mut reciprocal = false;
        if c.reciprocal {
            match pattern(Construction::Reciprocal) {
                Some(Pattern::AsReflexive) => {
                    c.reciprocal = false;
                    c.reflexive = true;
                }
                Some(Pattern::TwoClauses) => {}
                _ => reciprocal = std::mem::take(&mut c.reciprocal),
            }
        }
        let body = pattern(Construction::Reflexive) == Some(Pattern::PossessedNoun);
        let reflexive = !body && std::mem::take(&mut c.reflexive);
        let mut c = self.speaker.reworded(&c);
        c.reflexive = reflexive;
        c.reciprocal = reciprocal;
        c.than = than;
        c.focus = focus;
        // A form for prohibitions says 'do not' by itself.
        c.negative |= c.form == Some("PROH");
        // 'A dog is in the house' is no news beside 'there is a dog'.
        let posture = pattern(Construction::Existence);
        c.exists = exists && !matches!(posture, Some(Pattern::Have | Pattern::Posture));
        // English does not say 'has a dog' of nobody.
        c.subject.unsaid &= !(exists && posture == Some(Pattern::Have));
        c
    }

    fn agreement(&self, np: &Np, outer: Option<Agreement>) -> Agreement {
        let english = &self.speaker.cat.sentences.english;
        let pronoun = match &np.head {
            Head::Pronoun(Person::Sg3) if np.same && outer.is_some() => outer.map(|o| o.pronoun),
            Head::Pronoun(Person::Sg3) => {
                let mut forms = [
                    ("he", ["he", "him", "his"]),
                    ("she", ["she", "her", "hers"]),
                ]
                .into_iter();
                let found = forms.find(|(_, all)| all.iter().any(|p| self.mentions(p)));
                found.map(|(p, _)| p)
            }
            Head::Noun(t) => t.concept(self.speaker.choice).and_then(|c| {
                let among = |list: &[ConceptId]| list.iter().any(|x| x.0 == c);
                if among(&english.he) {
                    Some("he")
                } else if among(&english.she) {
                    Some("she")
                } else {
                    None
                }
            }),
            _ => None,
        };
        let many = |np: &Np| {
            let people = matches!(&np.head, Head::Noun(t)
                if t.concept(self.speaker.choice) == Some("people"));
            np.plural || people || np.and.is_some() || np.number.is_some_and(|n| n > 1)
        };
        let person = match &np.head {
            Head::Gap => outer.map_or(Person::Sg3, |o| o.person),
            Head::Pronoun(p) => *p,
            _ if many(np) => Person::Pl3,
            _ => Person::Sg3,
        };
        Agreement {
            person,
            pronoun: subject_form(person, pronoun.unwrap_or("it")),
        }
    }

    fn phrase(&self, np: &Np, object: bool, outer: Option<Agreement>) -> Option<String> {
        let mut out = match &np.head {
            Head::Gap => String::new(),
            Head::Question(t) => self.word(t, "")?,
            Head::Pronoun(Person::Sg3) if object && !np.same => {
                let mut all = ["him", "it", "her", "he", "she"].into_iter();
                let found = all.find(|p| self.mentions(p));
                object_form(found.unwrap_or("it")).to_owned()
            }
            Head::Pronoun(_) => {
                let subject = self.agreement(np, outer).pronoun;
                let form = if object {
                    object_form(subject)
                } else {
                    subject
                };
                form.to_owned()
            }
            Head::Noun(t) => self.noun(np, t, outer)?,
        };
        if let Some(clause) = &np.relative {
            let relative = self.relative(clause, self.agreement(np, outer))?;
            out = format!("{out} {relative}");
        }
        if let Some(second) = &np.and {
            out = format!("{out} and {}", self.phrase(second, object, outer)?);
        }
        Some(out)
    }

    fn noun(&self, np: &Np, noun: &Term, outer: Option<Agreement>) -> Option<String> {
        let plural = np.plural || np.number.is_some_and(|n| n > 1);
        // Some words are plural as they are.
        let people = noun.concept(self.speaker.choice) == Some("people");
        let form = if plural && !people { "pl" } else { "" };
        let noun = self.word(noun, form)?;
        let adjective = match &np.adjective {
            Some(a) => self.word(a, "")?,
            None => String::new(),
        };
        let inner = joined([adjective, noun.clone()]);
        let first = if let Some(owner) = &np.possessor {
            if matches!(owner.head, Head::Pronoun(_)) {
                let subject = self.agreement(owner, outer).pronoun;
                // Somebody's whom nobody has named.
                let unnamed = subject == "it" && !self.mentions("its");
                possessive_form(if unnamed { "they" } else { subject }).to_owned()
            } else {
                let owner = self.phrase(owner, false, outer)?;
                let s = if owner.ends_with('s') { "'" } else { "'s" };
                format!("{owner}{s}")
            }
        } else if let Some(d) = &np.demonstrative {
            self.word(d, "")?
        } else if !np.indefinite {
            "the".to_owned()
        } else if plural || people || np.number.is_some() || np.quantifier.is_some() {
            String::new()
        } else {
            // A mass has no article, as the free translation shows.
            let free = self.free.to_lowercase();
            let article = article(&inner);
            let counted = [article, "no"]
                .iter()
                .any(|a| free.contains(&format!("{a} {inner}")));
            if counted {
                article.to_owned()
            } else {
                String::new()
            }
        };
        let quantifier = match &np.quantifier {
            Some(q) => self.word(q, "")?,
            None => String::new(),
        };
        let number = np.number.map(numeral).unwrap_or_default();
        Some(joined([first, number, quantifier, inner]))
    }

    /// 'that the man killed', 'that killed the man'.
    fn relative(&self, clause: &Clause, noun: Agreement) -> Option<String> {
        let clause = self.sentence(clause, Some(noun), VerbForm::Finite)?;
        Some(format!("that {clause}"))
    }

    /// The verb with what negates it and tells its time.
    fn verb(&self, c: &Clause, subject: Agreement, form: VerbForm) -> Option<String> {
        let singular = subject.person == Person::Sg3;
        let is = |concept: &str| c.verb == Term::of(concept);
        let not = |v: String| if c.negative { format!("{v} not") } else { v };
        let past = matches!(c.tense, Time::Past | Time::Recent | Time::Remote);
        let be = match (subject.person, past) {
            (Person::Sg1 | Person::Sg3, true) => "was",
            (_, true) => "were",
            (Person::Sg1, false) => "am",
            (Person::Sg3, false) => "is",
            (_, false) => "are",
        };
        let passive = c.voice == Some(VoiceKind::Passive);
        let bare = if passive {
            format!("be {}", self.word(&c.verb, "part")?)
        } else {
            self.word(&c.verb, "")?
        };
        match form {
            VerbForm::Participle => {
                let doing = self.word(&c.verb, "ing")?;
                let not = if c.negative { "not " } else { "" };
                return Some(format!("{not}{doing}"));
            }
            VerbForm::Bare => {
                let not = if c.negative { "not " } else { "" };
                return Some(format!("{not}{bare}"));
            }
            VerbForm::Finite => {}
        }
        if c.command && c.subject.unsaid {
            return Some(if c.negative {
                format!("do not {bare}")
            } else {
                bare
            });
        }
        if c.tense == Time::Future {
            return Some(format!("{} {bare}", not("will".to_owned())));
        }
        if passive {
            let done = self.word(&c.verb, "part")?;
            return Some(format!("{} {done}", not(be.to_owned())));
        }
        if is("be") {
            return Some(not(be.to_owned()));
        }
        if c.negative {
            let does = match (past, singular) {
                (true, _) => "did",
                (false, true) => "does",
                (false, false) => "do",
            };
            return Some(format!("{does} not {bare}"));
        }
        let form = match (past, singular) {
            (true, _) => "past",
            (false, true) => "s",
            (false, false) => "",
        };
        self.word(&c.verb, form)
    }

    /// An oblique phrase. The one with which a language marks a possessor or
    /// a standard of comparison has the English word for its case.
    fn oblique(&self, o: &Oblique, outer: Agreement) -> Option<String> {
        let np = self.phrase(&o.np, true, Some(outer))?;
        let word = match &o.word {
            Some(w) => self.word(w, "")?,
            None => String::new(),
        };
        let marked = match o.role {
            ObliqueRole::Source | ObliqueRole::Possessor => self.speaker.marked_by(o),
            _ => None,
        };
        let word = match (o.role, marked) {
            (ObliqueRole::Recipient | ObliqueRole::SecondObject, _) | (_, Some("DAT")) => "to",
            (_, Some("ABL")) => "from",
            (ObliqueRole::Goal, _) if word == "in" => "into",
            (ObliqueRole::Goal, _) if word == "at" => "to",
            _ => &word,
        };
        Some(format!("{word} {np}"))
    }

    /// A clause without those joined to it. `outer` is the subject of the
    /// clause it belongs to, or the noun that it modifies.
    fn clause(&self, c: &Clause, outer: Option<Agreement>, form: VerbForm) -> Option<String> {
        // Of a passive, the meaning still has the one acted on as its object.
        let mut c = c.clone();
        match c.voice {
            Some(VoiceKind::Passive) => {
                if let Some(patient) = c.object.take() {
                    c.subject = patient;
                }
            }
            Some(VoiceKind::Antipassive) => c.object = None,
            Some(VoiceKind::Reflexive | VoiceKind::Reciprocal) | None => {}
        }
        // Who is made to do something, and what they are made to do.
        let mut made = String::new();
        if c.caused || c.causer.is_some() {
            let done = if c.caused {
                c.object.take()
            } else {
                let causer = c.causer.take()?;
                Some(std::mem::replace(&mut c.subject, causer))
            };
            let done = self.phrase(&done?, true, outer)?;
            let object = match c.object.take() {
                Some(o) => self.phrase(&o, true, outer)?,
                None => String::new(),
            };
            made = joined([done, self.word(&c.verb, "")?, object]);
            c.verb = Term::of("make");
        }
        let subject = self.agreement(&c.subject, outer);
        let said = if c.subject.unsaid || form == VerbForm::Bare {
            String::new()
        } else {
            self.phrase(&c.subject, false, outer)?
        };
        let exists = c.verb == Term::of("be")
            && c.adjective.is_none()
            && c.noun.is_none()
            && c.that.is_none()
            && c.obliques.is_empty();
        let mut verb = if exists && !c.exists {
            self.existing(&c, subject)
        } else {
            self.verb(&c, subject, form)?
        };
        // The verb with which languages say 'more than' is that for winning.
        if self.literal && self.exceeds(&c) {
            let past = matches!(c.tense, Time::Past | Time::Recent | Time::Remote);
            verb = match (past, subject.person) {
                (true, _) => "exceeded",
                (false, Person::Sg3) => "exceeds",
                (false, _) => "exceed",
            }
            .to_owned();
        }
        let mut object = match (&c.object, &c.noun) {
            (Some(np), _) => self.phrase(np, true, Some(subject))?,
            (None, Some(np)) => self.phrase(np, false, Some(subject))?,
            (None, None) => String::new(),
        };
        if let Some(a) = &c.adjective {
            object = self.word(a, if c.than.is_some() { "er" } else { "" })?;
            object = match c.degree {
                Some(Degree::Very) => format!("very {object}"),
                Some(Degree::TooMuch) => format!("too {object}"),
                None => object,
            };
        }
        if c.reflexive {
            reflexive_form(subject.pronoun).clone_into(&mut object);
        } else if c.reciprocal {
            "each other".clone_into(&mut object);
        }
        if let Some(than) = &c.than {
            object = format!("{object} than {}", self.phrase(than, true, Some(subject))?);
        }
        let mut rest: Vec<String> = vec![made];
        for o in &c.obliques {
            rest.push(self.oblique(o, subject)?);
        }
        if let Some(to) = &c.to {
            rest.push(format!(
                "to {}",
                self.sentence(to, Some(subject), VerbForm::Bare)?
            ));
        }
        if let Some(that) = &c.that {
            rest.push(if that.bare {
                format!("to {}", self.sentence(that, Some(subject), VerbForm::Bare)?)
            } else {
                format!(
                    "that {}",
                    self.sentence(that, Some(subject), VerbForm::Finite)?
                )
            });
        }
        let rest = joined(rest);
        let focus = self.speaker.pattern(Construction::Focus);
        let cleft = !self.literal || focus == Some(Pattern::Cleft);
        Some(match c.focus {
            Some(FocusPart::Object) if cleft => {
                format!("it was {object} that {}", joined([said, verb, rest]))
            }
            Some(FocusPart::Object) if focus == Some(Pattern::Fronted) => {
                joined([object, said, verb, rest])
            }
            Some(FocusPart::Subject) if cleft => {
                format!("it was {said} that {}", joined([verb, object, rest]))
            }
            _ if c.exists => format!("there {}", joined([verb, said, object, rest])),
            _ if form == VerbForm::Participle => {
                format!("{said}, {},", joined([verb, object, rest]))
            }
            _ => joined([said, verb, object, rest]),
        })
    }

    fn existing(&self, c: &Clause, subject: Agreement) -> String {
        let past = matches!(c.tense, Time::Past | Time::Recent | Time::Remote);
        let singular = subject.person == Person::Sg3;
        match (c.negative, past, singular) {
            (true, true, _) => "did not exist",
            (true, false, true) => "does not exist",
            (true, false, false) => "do not exist",
            (false, true, _) => "existed",
            (false, false, true) => "exists",
            (false, false, false) => "exist",
        }
        .to_owned()
    }

    /// Whether this is the second clause of a comparison made with a verb.
    fn exceeds(&self, c: &Clause) -> bool {
        let exceed = Some(Pattern::Exceed);
        let mut all = [Construction::Comparison, Construction::Excess].into_iter();
        all.any(|x| self.speaker.pattern(x) == exceed)
            && c.verb == Term::of("win")
            && c.subject.unsaid
    }

    /// A clause and those joined to it.
    fn sentence(&self, c: &Clause, outer: Option<Agreement>, form: VerbForm) -> Option<String> {
        // Whom a later 'he' stands for, whatever becomes of the subject here.
        let subject = self.agreement(&c.subject, outer);
        let c = &self.put(c);
        let form = if form == VerbForm::Finite && c.form == Some("PTCP") {
            VerbForm::Participle
        } else {
            form
        };
        let mut out = self.clause(c, outer, form)?;
        let same = |second: &Clause| -> Option<String> {
            let mut second = second.clone();
            // English leaves out a subject that is the first one's too.
            second.subject.unsaid |= second.subject.same;
            self.sentence(&second, Some(subject), VerbForm::Finite)
        };
        if let Some(np) = &c.frame {
            out = format!("as for {}, {out}", self.phrase(np, true, outer)?);
        }
        if let Some(next) = &c.next {
            let comma = if form == VerbForm::Participle {
                ""
            } else {
                ","
            };
            let next = self.sentence(next, Some(subject), VerbForm::Finite)?;
            out = format!("{out}{comma} {next}");
        }
        for second in c.and.iter().chain(&c.then) {
            let second = same(second)?;
            out = format!("{out} and {second}");
        }
        if let Some(why) = &c.because {
            let why = self.sentence(why, Some(subject), VerbForm::Finite)?;
            out = format!("{out} because {why}");
        }
        if let Some(purpose) = &c.purpose {
            let pattern = self.speaker.pattern(Construction::Purpose);
            let own = self.literal && pattern == Some(Pattern::Clause);
            let inner = self.sentence(
                purpose,
                Some(subject),
                if own {
                    VerbForm::Finite
                } else {
                    VerbForm::Bare
                },
            )?;
            out = format!("{out} {} {inner}", if own { "so that" } else { "to" });
        }
        for (word, clause) in [("if", &c.condition), ("when", &c.when)] {
            if let Some(clause) = clause {
                let clause = self.sentence(clause, Some(subject), VerbForm::Finite)?;
                out = format!("{word} {clause}, {out}");
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalogue::Evidence;
    use crate::grammar::construction::{Construction, Pattern};
    use crate::lexicon::catalogue::ConceptId;
    use crate::phonology::orthography::Orthography;
    use crate::rng::Seed;
    use crate::sentence::build::Speaker;

    /// The literal translation of an example's first filling, in a language
    /// that has only this pattern for the construction.
    fn literal(id: &str, construction: Construction, pattern: Pattern) -> Option<String> {
        let cat = crate::data::Catalogue::load_default().expect("data loads");
        let mut lang = crate::proto_language(Seed(7), &cat);
        lang.grammar
            .syntax
            .constructions
            .insert(construction, pattern);
        let template = cat.sentences.examples.iter().find(|t| t.id == id);
        let template = template.expect("an example");
        let choice = &template.fillings[0];
        let free = cat
            .sentences
            .translate(&cat.lexicon, &template.english, choice);
        let spelled = (&lang, &Orthography::default());
        Speaker::new(&cat, spelled, choice, Evidence::Seen)
            .literal(&template.clause, &free.expect("English"))
    }

    /// The same for a sentence of the parallel texts.
    fn literal_of_text(english: &str, construction: Construction, pattern: Pattern) -> String {
        let cat = crate::data::Catalogue::load_default().expect("data loads");
        let mut lang = crate::proto_language(Seed(7), &cat);
        let constructions = &mut lang.grammar.syntax.constructions;
        constructions.insert(construction, pattern);
        let mut all = cat.sentences.texts.iter().flat_map(|t| &t.sentences);
        let sentence = all.find(|s| s.english == english).expect("a sentence");
        let choice = [("work".to_owned(), ConceptId("work".to_owned()))].into();
        let free = cat.sentences.translate(&cat.lexicon, english, &choice);
        let spelled = (&lang, &Orthography::default());
        Speaker::new(&cat, spelled, &choice, Evidence::Seen)
            .literal(&sentence.clause, &free.expect("English"))
            .expect("not the same literally")
    }

    #[test]
    fn words_agree_with_whom_they_are_about() {
        use Construction as C;
        use Pattern as P;
        let stronger = "“I am stronger than you.”";
        assert_eq!(
            literal_of_text(stronger, C::Comparison, P::Exceed),
            "I am strong, exceed you."
        );
        let father = "His father wanted to {work}, and the boy wanted to sleep.";
        assert_eq!(
            literal_of_text(father, C::Wanting, P::Clause),
            "His father wanted that he works and the boy wanted that he sleeps."
        );
    }

    #[test]
    fn a_construction_unlike_the_english_one_is_put_literally() {
        use Construction as C;
        use Pattern as P;
        let cases = [
            (
                "existence",
                C::Existence,
                P::Have,
                "It has a wolf in the forest.",
            ),
            (
                "comparison",
                C::Comparison,
                P::Exceed,
                "The bear is strong, exceeds the wolf.",
            ),
            (
                "comparison",
                C::Comparison,
                P::Contrast,
                "The bear is strong, the wolf is not strong.",
            ),
            (
                "possession",
                C::Possession,
                P::PossessorOf,
                "The man's dog exists.",
            ),
            (
                "possession",
                C::Possession,
                P::PossessorTopic,
                "As for the man, a dog exists.",
            ),
            (
                "possession",
                C::Possession,
                P::WithPossessed,
                "The man is with a dog.",
            ),
            (
                "wanting",
                C::Wanting,
                P::Clause,
                "The child wants that he eats the bread.",
            ),
            (
                "chain",
                C::Chaining,
                P::Serial,
                "The man took the spear, killed the bear.",
            ),
            ("focus", C::Focus, P::Fronted, "The wolf the man killed."),
            (
                "existence",
                C::Existence,
                P::Posture,
                "A wolf sits in the forest.",
            ),
            (
                "recipient",
                C::Giving,
                P::RecipientAsObject,
                "The woman gave the child with an egg.",
            ),
            (
                "purpose",
                C::Purpose,
                P::Clause,
                "The man came so that he buys the horse.",
            ),
        ];
        for (id, construction, pattern, expected) in cases {
            let got = literal(id, construction, pattern);
            assert_eq!(got.as_deref(), Some(expected));
        }
    }

    #[test]
    fn a_construction_like_the_english_one_needs_nothing_more() {
        use Construction as C;
        use Pattern as P;
        for (id, construction, pattern) in [
            ("comparison", C::Comparison, P::ThanWord),
            ("possession", C::Possession, P::Have),
            ("existence", C::Existence, P::Be),
            ("wanting", C::Wanting, P::BareVerb),
            ("chain", C::Chaining, P::Coordination),
            ("focus", C::Focus, P::Cleft),
            ("purpose", C::Purpose, P::VerbalNoun),
            ("recipient", C::Giving, P::RecipientMarked),
            ("recipient", C::Giving, P::TwoObjects),
            ("command", C::Focus, P::InPlace),
            ("prohibition", C::Prohibition, P::OwnForm),
            ("transitive", C::Focus, P::InPlace),
            ("condition", C::Focus, P::InPlace),
        ] {
            assert_eq!(literal(id, construction, pattern), None, "{id}");
        }
    }
}
