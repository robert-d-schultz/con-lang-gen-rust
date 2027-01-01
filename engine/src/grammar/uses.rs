//! What the values of a category are said of (docs/parts/grammar.md, "What the
//! values are for"): the data list the uses, and for each the values that
//! say it, best first.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::CategorySystem;
use super::terms::Category;
use crate::lexicon::catalogue::Gram;

/// Something that a value of a category can be used for.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    // How many there are.
    One,
    Two,
    Three,
    Few,
    Many,
    // What a noun phrase is to the event.
    Subject,
    Agent,
    Object,
    Owner,
    Place,
    Goal,
    Source,
    Instrument,
    Companion,
    Recipient,
    /// The one who has something, where that is said as 'it is at him'.
    Holder,
    // When it happens.
    Remote,
    Recent,
    Past,
    Present,
    Future,
    // How it unfolds.
    Completed,
    Underway,
    Lasting,
    Habitual,
    // What the speaker makes of it.
    Stated,
    Wanted,
    Wished,
    Unreal,
    // How the speaker knows it.
    Seen,
    Unseen,
    Inferred,
    Reported,
}

impl Use {
    pub const ALL: [Self; 33] = [
        Self::One,
        Self::Two,
        Self::Three,
        Self::Few,
        Self::Many,
        Self::Subject,
        Self::Agent,
        Self::Object,
        Self::Owner,
        Self::Place,
        Self::Goal,
        Self::Source,
        Self::Instrument,
        Self::Companion,
        Self::Recipient,
        Self::Holder,
        Self::Remote,
        Self::Recent,
        Self::Past,
        Self::Present,
        Self::Future,
        Self::Completed,
        Self::Underway,
        Self::Lasting,
        Self::Habitual,
        Self::Stated,
        Self::Wanted,
        Self::Wished,
        Self::Unreal,
        Self::Seen,
        Self::Unseen,
        Self::Inferred,
        Self::Reported,
    ];
}

/// One use, and the values that serve for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UseData {
    pub category: Category,
    #[serde(rename = "use")]
    pub name: Use,
    /// The values that say it, best first. In a language with none of them
    /// the unmarked value does.
    pub by: Vec<Gram>,
    /// Whether in a language with none of them another word does instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub or_a_word: bool,
    /// The use in words, to follow "is used for".
    pub means: String,
}

/// Several uses that have one name between them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WholeUse {
    pub uses: Vec<Use>,
    pub means: String,
}

/// `[uses]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Uses {
    pub single: Vec<UseData>,
    /// Larger ones first.
    pub whole: Vec<WholeUse>,
}

impl Uses {
    /// The values that say something, best first.
    pub fn by(&self, name: Use) -> impl Iterator<Item = &str> {
        let data = self.single.iter().find(|u| u.name == name);
        data.into_iter().flat_map(|u| &u.by).map(|g| g.0.as_str())
    }

    /// What a value is used for in a language with these values.
    #[must_use]
    pub fn of(&self, system: &CategorySystem, gram: &Gram) -> Vec<Use> {
        let mut all = self.single.iter();
        let mut out = Vec::new();
        for u in all.by_ref().filter(|u| u.category == system.category) {
            let mut said = u.by.iter().filter(|g| system.values.contains(g));
            let value = match said.next() {
                None if u.or_a_word => None,
                None => system.values.first(),
                some => some,
            };
            if value == Some(gram) {
                out.push(u.name);
            }
        }
        out
    }

    /// Some uses in words, those that have a name together under that name.
    #[must_use]
    pub fn in_words(&self, uses: &[Use]) -> Vec<&str> {
        let mut left = uses.to_vec();
        let mut out = Vec::new();
        for w in &self.whole {
            if w.uses.iter().all(|u| left.contains(u)) {
                left.retain(|u| !w.uses.contains(u));
                out.push(w.means.as_str());
            }
        }
        let singles = self.single.iter().filter(|u| left.contains(&u.name));
        out.extend(singles.map(|u| u.means.as_str()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::grammar::Expression;
    use crate::grammar::terms::Host;

    /// A marked value that served for nothing would never be said.
    #[test]
    fn every_value_of_every_system_has_a_use() {
        let cat = Catalogue::load_default().expect("data loads");
        let uses = &cat.grammar.uses;
        let mut seen = 0;
        for c in cat.grammar.all_categories() {
            if !uses.single.iter().any(|u| u.category == c.name) {
                continue;
            }
            for s in &c.systems {
                let system = CategorySystem {
                    category: c.name,
                    host: Host::Verb,
                    values: s.values.clone(),
                    expression: Expression::Affix,
                    rank: 0,
                };
                for g in &s.values[1..] {
                    let of = uses.of(&system, g);
                    assert!(!of.is_empty(), "{:?} {g} of {:?}", c.name, s.values);
                    assert!(!uses.in_words(&of).is_empty());
                    seen += 1;
                }
            }
        }
        assert!(seen > 50, "{seen}");
    }

    /// Uses with a name together are told of by it, and none is left out.
    #[test]
    fn uses_are_named_together() {
        let cat = Catalogue::load_default().expect("data loads");
        let uses = &cat.grammar.uses;
        let past = [Use::Remote, Use::Recent, Use::Past];
        assert_eq!(uses.in_words(&past).len(), 1);
        assert_eq!(uses.in_words(&[Use::Remote, Use::Future]).len(), 2);
        assert!(uses.in_words(&[]).is_empty());
    }
}
