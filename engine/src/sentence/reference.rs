//! What each noun phrase of a sentence does in the talk: whether it takes up
//! what was mentioned, brings in something new, or means no certain thing.
//! The data says only whether a noun phrase is definite, as English has it;
//! the rest follows from what surrounds it.

use std::collections::BTreeSet;

use super::catalogue::{Choice, Clause, Head, Np, Term};
use crate::grammar::functions::Reference;

/// What has been spoken of, and what will be.
pub(super) struct Discourse<'a> {
    choice: &'a Choice,
    /// The concepts mentioned so far.
    mentioned: BTreeSet<String>,
    /// Those that later sentences mention.
    later: BTreeSet<String>,
    /// The subject of the last clause.
    subject: Option<Term>,
}

impl<'a> Discourse<'a> {
    pub fn new(choice: &'a Choice) -> Self {
        Self {
            choice,
            mentioned: BTreeSet::new(),
            later: BTreeSet::new(),
            subject: None,
        }
    }

    /// The clause with every noun phrase's use of reference decided, given
    /// the sentences that follow it.
    pub fn follow<'b>(
        &mut self,
        clause: &Clause,
        next: impl IntoIterator<Item = &'b Clause>,
    ) -> Clause {
        let mut c = clause.clone();
        let choice = self.choice;
        self.later = next
            .into_iter()
            .flat_map(|c| super::catalogue::named(c, choice))
            .map(str::to_owned)
            .collect();
        self.clause(&mut c, false);
        c
    }

    /// `open` says whether the clause leaves it open that there is any such
    /// thing.
    fn clause(&mut self, c: &mut Clause, open: bool) {
        for before in [&mut c.condition, &mut c.when].into_iter().flatten() {
            self.clause(before, true);
        }
        let open = open
            || c.negative
            || c.command
            || c.question.is_some()
            || c.modal.is_some()
            || c.tense == super::catalogue::Time::Future;
        // What the clauses after this one take up is worth bringing in.
        let after = [&c.to, &c.purpose, &c.that, &c.because, &c.and, &c.then];
        let after = after.into_iter().flatten();
        let after = after.flat_map(|c| super::catalogue::named(c, self.choice));
        let after: BTreeSet<String> = after.map(str::to_owned).collect();
        let later = self.later.clone();
        self.later.extend(after);
        self.phrase(&mut c.subject, open, true);
        for np in c.causer.iter_mut().chain(&mut c.object).chain(&mut c.than) {
            self.phrase(np, open, false);
        }
        // 'He is a smith' speaks of no smith but him.
        if let Some(np) = &mut c.noun {
            self.phrase(np, true, false);
        }
        for o in &mut c.obliques {
            self.phrase(&mut o.np, open, false);
        }
        self.later = later;
        for meant in [&mut c.to, &mut c.purpose].into_iter().flatten() {
            self.clause(meant, true);
        }
        let further = [&mut c.that, &mut c.because, &mut c.and, &mut c.then];
        for next in further.into_iter().flatten() {
            self.clause(next, open);
        }
    }

    fn phrase(&mut self, np: &mut Np, open: bool, subject: bool) {
        // A subject looks back by itself; elsewhere, 'his' in 'he sat in his
        // house' is the subject's.
        if subject {
            let meant = match &np.head {
                Head::Noun(t) => Some(t),
                _ => np.stands_for.as_ref(),
            };
            self.subject = meant.cloned().or_else(|| self.subject.take());
        } else if np.same && np.stands_for.is_none() && matches!(np.head, Head::Pronoun(_)) {
            np.stands_for.clone_from(&self.subject);
        }
        if let Some(owner) = &mut np.possessor {
            self.phrase(owner, open, false);
        }
        if let Head::Noun(t) = &np.head
            && let Some(concept) = t.concept(self.choice)
        {
            let known = self.mentioned.contains(concept);
            let new = if open {
                Reference::Nonspecific
            } else if subject || self.later.contains(concept) {
                Reference::Introduced
            } else {
                Reference::Incidental
            };
            // What is pointed at is as good as mentioned.
            let found = match (np.indefinite, known || np.demonstrative.is_some()) {
                (true, _) => new,
                (false, true) => Reference::Anaphoric,
                (false, false) => Reference::Unique,
            };
            np.reference.get_or_insert(found);
            self.mentioned.insert(concept.to_owned());
        }
        if let Some(clause) = &mut np.relative {
            self.clause(clause, open);
        }
        if let Some(second) = &mut np.and {
            self.phrase(second, open, subject);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentence::catalogue::Term;

    fn a(noun: &str, indefinite: bool) -> Np {
        Np {
            indefinite,
            ..Np::of(Head::Noun(Term::of(noun)))
        }
    }

    #[test]
    fn a_thing_is_new_and_then_known() {
        let choice = Choice::new();
        let saw = |object: Np| Clause {
            object: Some(object),
            ..Clause::of(a("man", false), Term::of("see"))
        };
        let (first, second) = (saw(a("dog", true)), saw(a("dog", false)));
        let mut talk = Discourse::new(&choice);
        let of = |c: &Clause| {
            let object = c.object.as_ref().expect("an object");
            (c.subject.reference, object.reference)
        };
        let one = talk.follow(&first, [&second]);
        use Reference as R;
        assert_eq!(of(&one), (Some(R::Unique), Some(R::Introduced)));
        let two = talk.follow(&second, []);
        assert_eq!(of(&two), (Some(R::Anaphoric), Some(R::Anaphoric)));
        let alone = Discourse::new(&choice).follow(&first, []);
        assert_eq!(of(&alone).1, Some(R::Incidental));
        let mut this = a("dog", false);
        this.demonstrative = Some(Term::of("this"));
        let pointed = Discourse::new(&choice).follow(&saw(this), []);
        assert_eq!(of(&pointed), (Some(R::Unique), Some(R::Anaphoric)));
        let mut never = first.clone();
        never.negative = true;
        let never = Discourse::new(&choice).follow(&never, []);
        assert_eq!(of(&never).1, Some(R::Nonspecific));
    }
}
