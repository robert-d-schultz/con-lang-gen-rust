//! What the events of the grammar do to a language's forms.

use std::collections::BTreeSet;

use super::super::events::{GrammarEvent, Innovation, NewParadigm};
use super::super::form::{Unit, segments};
use super::{
    CellTrace, ExponentTrace, Ground, ParadigmTrace, Shapes, State, reduced, same_grams, settle,
    unstressed,
};
use crate::grammar::terms::{Alignment, Category, Host, PolarQuestion};
use crate::grammar::{
    CategorySystem, Exponent, Expression, Lever, Placement, Process, Suppletion, inflection,
    mostly_suffixes,
};
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::Gram;
use crate::phonology::catalogue::Side;
use crate::phonology::harmony::Harmony;
use crate::phonology::word::Morph;

impl State<'_> {
    /// Changes the grammar, and the forms with it, as an event says.
    pub fn enact(&mut self, event: &GrammarEvent) {
        event.enact_on(&mut self.syntax);
        match event {
            GrammarEvent::ValuesMerged {
                category,
                kept,
                lost,
                into,
                ..
            } => self.merge_values(*category, kept, lost, into),
            GrammarEvent::CategoryLost { category } => self.lose_category(*category),
            GrammarEvent::Grammaticalized {
                category,
                host,
                innovations,
                placement,
                paradigms,
            } => {
                self.show(*host, paradigms);
                self.grammaticalize(*category, *host, innovations, *placement);
            }
            GrammarEvent::Bound { category } => self.bind(*category),
            GrammarEvent::Levelled { lexeme } => {
                let g = self.ground();
                self.remake(&g, *lexeme);
            }
            GrammarEvent::StemChanged {
                category,
                gram,
                class,
                place,
                pairs,
            } => {
                let worn = self.exponents.iter_mut().filter(|e| {
                    e.live
                        && e.info.class == *class
                        && e.info.categories == [*category]
                        && e.info.grams == [gram.clone()]
                });
                for e in worn {
                    e.info.form = Morph(Vec::new());
                    e.units.clear();
                    e.second = None;
                    e.info.process = Some(Process::StemChange {
                        place: *place,
                        pairs: pairs.clone(),
                    });
                }
                self.refresh();
            }
            GrammarEvent::SuppletionArose {
                lexeme,
                from,
                host,
                category,
                gram,
                stem,
                paradigm,
            } => {
                if let Some(units) = self.lexeme(from.lexeme).cloned() {
                    let new = Suppletion {
                        lexeme: *lexeme,
                        host: *host,
                        category: *category,
                        gram: gram.clone(),
                        stem: stem.clone(),
                    };
                    self.suppletive.push((new, units));
                }
                let g = self.ground();
                if let Some(p) = paradigm {
                    self.show(*host, std::slice::from_ref(p));
                    self.fill(&g, *lexeme);
                }
                self.rebuild(|state, p, cells| {
                    let made = |c: CellTrace| {
                        if p.lexeme == *lexeme && c.value(*category) == Some(gram) {
                            state.realize(&g, p.lexeme, &c.grams).unwrap_or(c)
                        } else {
                            c
                        }
                    };
                    cells.into_iter().map(made).collect()
                });
            }
            GrammarEvent::SuppletionLost { lexeme } => {
                self.suppletive.retain(|(s, _)| s.lexeme != *lexeme);
                let g = self.ground();
                self.remake(&g, *lexeme);
            }
            GrammarEvent::ClassEmptied { class, kept } => {
                let moved: Vec<LexemeId> = self
                    .classes
                    .iter()
                    .filter(|(id, c)| **c == *class && !kept.contains(id))
                    .map(|(id, _)| *id)
                    .collect();
                for id in &moved {
                    self.classes.remove(id);
                }
                if kept.is_empty() {
                    for e in &mut self.exponents {
                        e.live &= e.info.class != Some(*class);
                    }
                }
                for c in self
                    .morphology
                    .classes
                    .iter_mut()
                    .filter(|c| c.id == *class)
                {
                    c.endings.clear();
                }
                let g = self.ground();
                for id in moved {
                    if self.paradigms.iter().any(|p| p.lexeme == id) {
                        self.remake(&g, id);
                    }
                }
                self.refresh();
            }
            GrammarEvent::HarmonyArose { harmony } => self.harmonize(harmony),
            GrammarEvent::HarmonyLost { .. } => self.harmonic = false,
            GrammarEvent::AffixesLevelled { kept } => self.level_affixes(*kept),
            GrammarEvent::QuestionParticle { source, .. } => {
                let g = self.ground();
                self.question = self
                    .lexeme(source.lexeme)
                    .map(|u| self.said(&g, &unstressed(u)));
            }
            GrammarEvent::ValueShifted {
                category,
                from,
                into,
                to,
                unmarked,
                dropped,
            } => {
                if let Some(lost) = dropped {
                    self.drop_value(*into, lost);
                }
                self.shift_value((*category, from), (*into, to), unmarked.as_ref());
            }
            GrammarEvent::NegatorDropped => self.lose_category(Category::Negation),
            // Nothing had the new range before.
            GrammarEvent::RangeChanged { category, from, to } => {
                self.merge_values(*category, from, to, to);
            }
            GrammarEvent::InclusiveArose { lexeme, paradigm } => {
                self.show(Host::Pronoun, paradigm.as_slice());
                let g = self.ground();
                self.fill(&g, *lexeme);
            }
            GrammarEvent::InclusiveLost { lexeme } => self.lose_inclusive(*lexeme),
            GrammarEvent::AgreementNumberLost { number } => self.lose_agreement(number),
            GrammarEvent::PronounsShowGender { paradigms } => self.show_gender(paradigms),
            // These change the syntax alone.
            GrammarEvent::RivalArose { .. }
            | GrammarEvent::RivalSpread { .. }
            | GrammarEvent::RivalFaded { .. }
            | GrammarEvent::RivalSettled { .. }
            | GrammarEvent::RivalWon { .. }
            | GrammarEvent::RelicLost { .. }
            | GrammarEvent::PatternChanged { .. }
            | GrammarEvent::LinkerChanged { .. }
            | GrammarEvent::CopulaChanged { .. }
            | GrammarEvent::NegationDoubled { .. }
            | GrammarEvent::ReflexiveChanged { .. }
            | GrammarEvent::DegreeWordChanged { .. }
            | GrammarEvent::ClassifierArose { .. }
            | GrammarEvent::ClassifierLost { .. }
            | GrammarEvent::ClassifierUseGained { .. }
            | GrammarEvent::ClassifierUseLost { .. }
            | GrammarEvent::AuxiliaryArose { .. }
            | GrammarEvent::AuxiliaryLost { .. } => {}
        }
        self.name_the_rest();
    }

    /// Gives the unmarked values the names that they have beside the others
    /// there are now.
    fn name_the_rest(&mut self) {
        let systems = self.morphology.categories.iter();
        let renamed = systems.filter_map(|s| {
            let was = s.values.first()?;
            let name = s.category.name_of_rest(&s.values)?;
            (*was != name).then(|| (s.category, was.clone(), name))
        });
        for (category, was, name) in renamed.collect::<Vec<_>>() {
            self.merge_values(category, &was, &name, &name);
        }
    }

    /// Adds sample paradigms, with no forms yet.
    fn show(&mut self, host: Host, paradigms: &[NewParadigm]) {
        self.paradigms
            .extend(paradigms.iter().map(|p| ParadigmTrace {
                lexeme: p.lexeme,
                host,
                person: p.person,
                gloss: p.gloss.clone(),
                cells: Vec::new(),
            }));
    }

    /// Fills in the sample paradigm of a word by the rules of the time.
    fn fill(&mut self, g: &Ground, lexeme: LexemeId) {
        self.rebuild(|state, p, cells| {
            if p.lexeme != lexeme {
                return cells;
            }
            let specs = state.morphology.cell_specs(p.host, p.person);
            let made = specs.iter().filter_map(|s| state.realize(g, lexeme, s));
            made.collect()
        });
    }

    /// The word for the 'we' that takes in the one spoken to is gone, and
    /// with it the difference that the verb made.
    fn lose_inclusive(&mut self, lexeme: LexemeId) {
        self.paradigms.retain(|p| p.lexeme != lexeme);
        self.suppletive.retain(|(s, _)| s.lexeme != lexeme);
        for category in [Category::Agreement, Category::ObjectAgreement] {
            let agreement = self.system(category);
            let values = agreement.map(|s| s.values.clone()).unwrap_or_default();
            for exclusive in &values {
                if exclusive.0.contains(".EXCL") {
                    let inclusive = Gram(exclusive.0.replace(".EXCL", ".INCL"));
                    let both = Gram(exclusive.0.replace(".EXCL", ""));
                    self.merge_values(category, exclusive, &inclusive, &both);
                }
            }
        }
        self.refresh();
    }

    /// The plural takes over a number of the verb's agreement.
    fn lose_agreement(&mut self, number: &Gram) {
        for category in [Category::Agreement, Category::ObjectAgreement] {
            let agreement = self.system(category);
            let values = agreement.map(|s| s.values.clone()).unwrap_or_default();
            // The first says that there is no object to mark.
            for value in values.iter().filter(|g| g.0.starts_with(['1', '2', '3'])) {
                let (person, rest) = value.0.split_at(1);
                if rest.split('.').next() == Some(number.0.as_str()) {
                    let plural = Gram(format!("{person}{}", rest.replacen(&number.0, "PL", 1)));
                    self.merge_values(category, &plural, value, &plural);
                }
            }
        }
    }

    /// Gives the pronoun of the third person the affixes that say the gender
    /// of a noun on what stands beside it.
    fn show_gender(&mut self, paradigms: &[NewParadigm]) {
        let Some(values) = self.system(Category::Gender).map(|s| s.values.clone()) else {
            return;
        };
        let category = Category::PronounGender;
        let rank = self.next_rank(Host::Pronoun);
        let unmarked = |state: &Self, c: Category, g: &Gram| {
            state.system(c).is_some_and(|s| s.values.first() == Some(g))
        };
        for value in &values {
            let own = self.exponents.iter().find(|e| {
                let mut parts = e.info.categories.iter().zip(&e.info.grams);
                e.live
                    && e.info.class.is_none()
                    && e.info.process.is_none()
                    && e.info.categories.contains(&Category::Gender)
                    && parts.all(|(c, g)| match c {
                        Category::Gender => g == value,
                        _ => unmarked(self, *c, g),
                    })
            });
            let units = own.map(|e| e.units.clone()).unwrap_or_default();
            let second = own.and_then(|e| e.second.clone());
            let placement = own.map_or(Placement::Suffix, |e| e.info.placement);
            let form = Morph(segments(&units));
            let grams = vec![value.clone()];
            self.exponents.push(ExponentTrace {
                info: Exponent::new(vec![category], grams, form, placement, rank),
                units,
                second,
                live: true,
            });
        }
        self.morphology.categories.push(CategorySystem {
            category,
            host: Host::Pronoun,
            values,
            expression: Expression::Affix,
            rank,
        });
        self.show(Host::Pronoun, paradigms);
        let g = self.ground();
        let third = |p: &&ParadigmTrace| p.host == Host::Pronoun && category.is_of(p.person);
        let shown: Vec<LexemeId> = (self.paradigms.iter().filter(third))
            .map(|p| p.lexeme)
            .collect();
        for lexeme in shown {
            self.fill(&g, lexeme);
        }
        self.refresh();
    }

    /// Remakes the cells of every paradigm.
    pub(super) fn rebuild(
        &mut self,
        mut make: impl FnMut(&Self, &ParadigmTrace, Vec<CellTrace>) -> Vec<CellTrace>,
    ) {
        for i in 0..self.paradigms.len() {
            let cells = std::mem::take(&mut self.paradigms[i].cells);
            let cells = make(self, &self.paradigms[i], cells);
            self.paradigms[i].cells = cells;
        }
    }

    /// Makes a harmony that a law has just brought into the words a rule of
    /// the language: each affix goes with its stem, before it as after it,
    /// and has a shape for each set of vowels.
    fn harmonize(&mut self, harmony: &Harmony) {
        let side_of = |units: &[Unit]| harmony.class(&segments(units));
        let words = self.ids.iter().zip(&self.lexemes);
        let second = words.filter(|(_, l)| side_of(l) == Side::Second);
        self.second = second.map(|(id, _)| *id).collect();
        let moved = |units: &[Unit], side: Side| -> Vec<Unit> {
            let moved = |u: &Unit| Unit {
                seg: harmony.to_side(u.seg, side),
                ..*u
            };
            units.iter().map(moved).collect()
        };
        let usual = self.usual_forms();
        for (e, usual) in self.exponents.iter_mut().zip(usual) {
            if !e.info.placement.is_particle() {
                e.units = moved(&usual.first, Side::First);
                let other = moved(&usual.first, Side::Second);
                e.second = (segments(&other) != segments(&e.units)).then_some(other);
            }
        }
        for p in &mut self.paradigms {
            let second = self.second.contains(&p.lexeme);
            let side = if second { Side::Second } else { Side::First };
            for c in &mut p.cells {
                if let Some(w) = c.words.get_mut(c.main) {
                    *w = moved(w, side);
                }
            }
        }
        self.harmonic = true;
        self.arose = Some(harmony.clone());
    }

    /// Leaves each affix that has two shapes only one, and remakes the
    /// paradigms of the words that took the other.
    pub(super) fn level_affixes(&mut self, kept: Side) {
        let mut g = self.ground();
        for (e, usual) in self.exponents.iter_mut().zip(&mut g.usual) {
            let shape = usual.of(kept == Side::Second).clone();
            if e.second.take().is_some() {
                e.units.clone_from(&shape);
            }
            *usual = Shapes::only(shape);
        }
        self.harmonic = false;
        self.rebuild(|state, p, cells| {
            let changes = state.is_second(p.lexeme) != (kept == Side::Second);
            if !changes {
                return cells;
            }
            let made = |c: CellTrace| state.realize(&g, p.lexeme, &c.grams).unwrap_or(c);
            cells.into_iter().map(made).collect()
        });
        self.second.clear();
        self.refresh();
    }

    pub(super) fn merge_values(
        &mut self,
        category: Category,
        kept: &Gram,
        lost: &Gram,
        into: &Gram,
    ) {
        if category == Category::Gender {
            if let Some(rules) = &mut self.morphology.gender {
                rules.rename(&[kept, lost], into);
            }
            for g in self
                .genders
                .values_mut()
                .filter(|g| **g == *kept || **g == *lost)
            {
                *g = into.clone();
            }
        }
        self.suppletive
            .retain(|(s, _)| (s.category, &s.gram) != (category, lost));
        for (s, _) in &mut self.suppletive {
            if (s.category, &s.gram) == (category, kept) {
                s.gram = into.clone();
            }
        }
        for e in &mut self.exponents {
            for (c, g) in e.info.categories.iter().zip(&mut e.info.grams) {
                if *c == category {
                    e.live &= g != lost;
                    if g == kept {
                        *g = into.clone();
                    }
                }
            }
        }
        for s in &mut self.morphology.categories {
            if s.category == category {
                s.values.retain(|g| g != lost);
                for g in s.values.iter_mut().filter(|g| *g == kept) {
                    *g = into.clone();
                }
            }
        }
        for p in &mut self.paradigms {
            p.cells.retain(|c| c.value(category) != Some(lost));
            for (c, g) in p.cells.iter_mut().flat_map(|c| &mut c.grams) {
                if *c == category && g == kept {
                    *g = into.clone();
                }
            }
        }
        self.refresh();
        // What agrees with it loses the value too.
        for c in category.agreeing() {
            if self.system(*c).is_some() {
                self.merge_values(*c, kept, lost, into);
            }
        }
    }

    /// Leaves what a value stood for without a mark, in nouns and pronouns
    /// alike if it is a case.
    fn drop_value(&mut self, category: Category, lost: &Gram) {
        let kinds = [category, Category::PronounCase];
        let of_case = usize::from(category == Category::Case);
        for &c in &kinds[..=of_case] {
            let Some(base) = first_of(&self.morphology.categories, c) else {
                continue;
            };
            if self.system(c).is_some_and(|s| s.values.contains(lost)) {
                self.merge_values(c, &base, lost, &base);
            }
        }
    }

    /// Has the marker of one value mark another. What marked that one before
    /// goes, and a category that is left with one value goes with it.
    fn shift_value(
        &mut self,
        (category, from): (Category, &Gram),
        (into, to): (Category, &Gram),
        unmarked: Option<&Gram>,
    ) {
        let first = |state: &Self, c: Category| first_of(&state.morphology.categories, c);
        // Pronouns keep the case system of nouns, as far as they have it.
        let both = [category, Category::PronounCase];
        let kinds = if category == Category::Case {
            &both[..]
        } else {
            &both[..1]
        };
        if category == into {
            let was = first(self, category);
            for &c in kinds {
                if self.system(c).is_some_and(|s| s.values.contains(from)) {
                    self.merge_values(c, from, to, to);
                }
                if let Some((was, name)) = was.as_ref().zip(unmarked)
                    && was != name
                    && first(self, c).as_ref() == Some(was)
                {
                    self.merge_values(c, was, name, name);
                }
            }
            return;
        }
        let was = first(self, into);
        if let Some((was, name)) = was.as_ref().zip(unmarked)
            && was != name
        {
            self.merge_values(into, was, name, name);
        }
        self.move_value((category, from), (into, to), unmarked);
    }

    /// The part of [`Self::shift_value`] that goes from one category to
    /// another.
    fn move_value(
        &mut self,
        (category, from): (Category, &Gram),
        (into, to): (Category, &Gram),
        unmarked: Option<&Gram>,
    ) {
        let Some(old) = self.system(category).cloned() else {
            return;
        };
        let (Some(base), Some(at)) = (
            old.values.first().cloned(),
            old.values.iter().position(|g| g == from),
        ) else {
            return;
        };
        let g = self.ground();
        let stays = old.values.len() > 2;
        // Beside what is left of its old category the marker stands next
        // further out.
        if stays {
            let of_host: BTreeSet<Category> = (self.morphology.categories.iter())
                .filter(|s| s.host == old.host)
                .map(|s| s.category)
                .collect();
            for s in &mut self.morphology.categories {
                s.rank += u8::from(of_host.contains(&s.category) && s.rank > old.rank);
            }
            for e in &mut self.exponents {
                let here = e.info.categories.iter().any(|c| of_host.contains(c));
                e.info.rank += u8::from(here && e.info.rank > old.rank);
            }
        }
        for (e, info) in self
            .exponents
            .iter_mut()
            .map(|e| (&mut e.live, &mut e.info))
        {
            *e &= !(info.categories == [into] && info.grams == [to.clone()]);
            if *e && info.categories == [category] {
                if info.grams == [from.clone()] {
                    info.categories = vec![into];
                    info.grams = vec![to.clone()];
                    info.rank += u8::from(stays);
                } else {
                    *e = stays;
                }
            }
        }
        self.suppletive
            .retain(|(s, _)| (s.category, &s.gram) != (into, to));
        for (s, _) in &mut self.suppletive {
            if (s.category, &s.gram) == (category, from) {
                (s.category, s.gram) = (into, to.clone());
            }
        }
        let systems = &mut self.morphology.categories;
        match systems.iter_mut().find(|s| s.category == into) {
            Some(s) if s.values.contains(to) => {}
            Some(s) => s.values.push(to.clone()),
            None => systems.push(CategorySystem {
                category: into,
                values: unmarked.into_iter().chain([to]).cloned().collect(),
                rank: old.rank + u8::from(stays),
                ..old.clone()
            }),
        }
        if stays {
            for s in systems.iter_mut().filter(|s| s.category == category) {
                s.values.remove(at);
            }
        } else {
            systems.retain(|s| s.category != category);
            self.suppletive.retain(|(s, _)| s.category != category);
        }
        let other = first_of(&self.morphology.categories, into);
        self.rebuild(|state, p, cells| {
            if p.host != old.host {
                return cells;
            }
            let specs = state.morphology.cell_specs(p.host, p.person);
            let class = state.classes.get(&p.lexeme).copied();
            let made = |spec: &Vec<(Category, Gram)>| {
                // The form had the old value and was unmarked for the new
                // category, if that was there.
                let is_new = spec.iter().any(|(c, g)| *c == into && g == to);
                let mut same = cells.iter().filter(|c| {
                    let value = |c: &CellTrace, x| c.value(x).cloned();
                    let rest = c.grams.iter().filter(|(x, _)| *x != category && *x != into);
                    let had = if is_new {
                        value(c, category).as_ref() == Some(from)
                            && value(c, into).is_none_or(|v| Some(v) == other)
                    } else {
                        let now = |x| spec.iter().find(|(c, _)| *c == x).map(|(_, g)| g.clone());
                        value(c, category) == now(category).or_else(|| Some(base.clone()))
                            && value(c, into).is_none_or(|v| Some(v) == now(into))
                    };
                    had && rest.into_iter().all(|g| spec.contains(g))
                });
                let fits = state.exponents_for(class, spec);
                let kept = same.next().and_then(|c| {
                    let mut c = c.clone();
                    let gone = c.exponents.clone().into_iter().flatten();
                    for e in gone.filter(|e| !fits.contains(e)) {
                        c = state.strip(&g, &c, e)?;
                    }
                    c.grams.clone_from(spec);
                    Some(c)
                });
                kept.or_else(|| state.realize(&g, p.lexeme, spec))
            };
            specs.iter().filter_map(made).collect()
        });
        self.refresh();
    }

    pub(super) fn lose_category(&mut self, category: Category) {
        let Some(unmarked) = self
            .system(category)
            .and_then(|s| s.values.first().cloned())
        else {
            return;
        };
        self.suppletive.retain(|(s, _)| s.category != category);
        let g = self.ground();
        let own: Vec<usize> = self
            .exponents_of(category)
            .filter(|&e| self.exponents[e].info.categories.len() == 1)
            .collect();
        for p in &mut self.paradigms {
            p.cells
                .retain(|c| c.value(category).is_none_or(|v| *v == unmarked));
            for c in &mut p.cells {
                c.grams.retain(|(x, _)| *x != category);
            }
        }
        for &e in &own {
            self.exponents[e].live = false;
        }
        // What the category shared its exponents with keeps them.
        for e in &mut self.exponents {
            if let Some(at) = e.info.categories.iter().position(|c| *c == category)
                && e.info.categories.len() > 1
            {
                e.live &= e.info.grams[at] == unmarked;
                e.info.categories.remove(at);
                e.info.grams.remove(at);
            }
        }
        self.morphology
            .categories
            .retain(|s| s.category != category);
        self.rebuild(|state, p, cells| {
            cells
                .into_iter()
                .filter_map(|c| {
                    let mut bare = Some(c.clone());
                    for &e in own.iter().filter(|e| c.exponents.contains(&Some(**e))) {
                        bare = bare.and_then(|b| state.strip(&g, &b, e));
                    }
                    bare.or_else(|| state.realize(&g, p.lexeme, &c.grams))
                })
                .collect()
        });
        let morphology = &self.morphology;
        self.paradigms
            .retain(|p| !morphology.categories_of(p.host, p.person).is_empty());
        if category == Category::Interrogative {
            self.syntax.polar_question = PolarQuestion::Intonation;
        }
        if category == Category::Definiteness {
            self.syntax.article_stacks = false;
        }
        for c in category.agreeing() {
            // A pronoun may go on showing what it means to be male or female,
            // as in English.
            if self.system(*c).is_some() && *c != Category::PronounGender {
                self.lose_category(*c);
            }
        }
        if !self.morphology.sorts_nouns() {
            self.genders.clear();
            if self.system(Category::PronounGender).is_none() {
                self.morphology.gender = None;
            } else if let Some(rules) = &mut self.morphology.gender {
                rules.endings.clear();
            }
        }
        self.refresh();
    }

    pub(super) fn grammaticalize(
        &mut self,
        category: Category,
        host: Host,
        innovations: &[Innovation],
        placement: Placement,
    ) {
        let mut g = self.ground();
        let is_new = self.system(category).is_none();
        let rank = self.next_rank(host);
        if is_new {
            self.morphology.categories.push(CategorySystem {
                category,
                host,
                values: Vec::new(),
                expression: if placement.is_particle() {
                    Expression::Particle
                } else {
                    Expression::Affix
                },
                rank,
            });
        }
        // The exponents to add to the cells that have each value, and those
        // they replace.
        let mut added: Vec<(Gram, usize)> = Vec::new();
        let mut replaced: Vec<usize> = Vec::new();
        for i in innovations {
            replaced.extend(
                self.exponents_of(category)
                    .filter(|&e| self.exponents[e].info.grams == [i.gram.clone()]),
            );
            let source = i.source.as_ref().and_then(|s| self.lexeme(s.lexeme));
            let units = source.map_or_else(Vec::new, |u| {
                let u = unstressed(u);
                if placement.is_particle() {
                    self.said(&g, &u)
                } else {
                    reduced(&u, &self.parent.phonotactics)
                }
            });
            if !units.is_empty() {
                added.push((i.gram.clone(), self.exponents.len()));
            }
            let shapes = if placement.is_particle() {
                Shapes::only(units)
            } else {
                self.alternating(&units)
            };
            let units = shapes.first.clone();
            g.usual.push(shapes.clone());
            self.exponents.push(ExponentTrace {
                info: Exponent {
                    source: i.source.clone(),
                    ..Exponent::new(
                        vec![category],
                        vec![i.gram.clone()],
                        Morph(segments(&units)),
                        placement,
                        rank,
                    )
                },
                units,
                second: shapes.second,
                live: true,
            });
            for s in &mut self.morphology.categories {
                if s.category == category && !s.values.contains(&i.gram) {
                    s.values.push(i.gram.clone());
                }
            }
        }
        for &e in &replaced {
            self.exponents[e].live = false;
        }
        self.rebuild(|state, p, cells| {
            let concerned = p.host == host && category.is_of(p.person);
            if !concerned || state.lexeme(p.lexeme).is_none() {
                return cells;
            }
            let specs = state.morphology.cell_specs(host, p.person);
            let second = state.is_second(p.lexeme);
            specs
                .iter()
                .filter_map(|spec| {
                    let value = spec.iter().find(|(c, _)| *c == category).map(|(_, g)| g);
                    let rest: Vec<(Category, Gram)> = spec
                        .iter()
                        .filter(|(c, _)| *c != category)
                        .cloned()
                        .collect();
                    let new = added.iter().find(|(gram, _)| Some(gram) == value);
                    let wanted = if is_new { &rest } else { spec };
                    // A form that is not finite is no finite one with more.
                    let shown = inflection::shows(&[category], spec);
                    let bare =
                        category == Category::Form && !inflection::shows(&[Category::Tense], spec);
                    let old = cells.iter().filter(|_| !bare);
                    let old = old.into_iter().find(|c| same_grams(&c.grams, wanted));
                    // An existing form keeps its shape under the new marking.
                    old.and_then(|c| {
                        let mut c = c.clone();
                        for &e in &replaced {
                            if c.exponents.contains(&Some(e)) {
                                c = state.strip(&g, &c, e)?;
                            }
                        }
                        c.grams.clone_from(spec);
                        if let Some((_, e)) = new.filter(|_| shown) {
                            state.attach(&g, &mut c, *e, g.usual[*e].of(second));
                        }
                        Some(c)
                    })
                    .or_else(|| state.realize(&g, p.lexeme, spec))
                })
                .collect()
        });
        self.refresh();
    }

    /// Joins a category's particles to their hosts as affixes, worn down to
    /// a syllable.
    pub(super) fn bind(&mut self, category: Category) {
        let mut g = self.ground();
        let Some(host) = self.system(category).map(|s| s.host) else {
            return;
        };
        let rank = self.next_rank(host);
        let particles: Vec<usize> = self
            .exponents_of(category)
            .filter(|&e| self.exponents[e].info.placement.is_particle())
            .collect();
        let old = self.clone();
        for &e in &particles {
            let worn = reduced(
                &unstressed(&self.exponents[e].units),
                &self.parent.phonotactics,
            );
            let shapes = self.alternating(&worn);
            let x = &mut self.exponents[e];
            x.info.placement = if x.info.placement == Placement::ParticleBefore {
                Placement::Prefix
            } else {
                Placement::Suffix
            };
            x.info.rank = rank;
            x.units.clone_from(&shapes.first);
            x.second.clone_from(&shapes.second);
            g.usual[e] = shapes;
        }
        self.rebuild(|state, p, cells| {
            cells
                .into_iter()
                .map(|c| {
                    let Some(&e) = particles.iter().find(|e| c.exponents.contains(&Some(**e)))
                    else {
                        return c;
                    };
                    let second = state.is_second(p.lexeme);
                    match old.strip(&g, &c, e) {
                        Some(mut bare) => {
                            state.attach(&g, &mut bare, e, g.usual[e].of(second));
                            bare
                        }
                        None => state.realize(&g, p.lexeme, &c.grams).unwrap_or(c),
                    }
                })
                .collect()
        });
        self.refresh();
    }

    /// Brings what follows from the categories and exponents up to date:
    /// how each category is expressed, the morphological type, alignment,
    /// and the side of the verb that negation is on.
    pub(super) fn refresh(&mut self) {
        let overt: Vec<&Exponent> = self
            .exponents
            .iter()
            .filter(|e| e.live && e.is_overt())
            .map(|e| &e.info)
            .collect();
        self.morphology.kind = settle(&mut self.morphology.categories, &overt);
        if let Some(suffixing) = mostly_suffixes(overt.iter().copied()) {
            self.morphology.suffixing = suffixing;
        }
        let live: BTreeSet<u8> = (self.exponents.iter().filter(|e| e.live))
            .filter_map(|e| e.info.class)
            .collect();
        self.morphology.classes.retain(|c| live.contains(&c.id));
        self.classes.retain(|_, c| live.contains(c));
        let negator = overt
            .iter()
            .find(|e| e.categories.contains(&Category::Negation))
            .map(|e| e.placement);
        if let Some(p) = negator {
            let before = matches!(p, Placement::Prefix | Placement::ParticleBefore);
            if self.syntax.is(Lever::NegationBeforeVerb) != before {
                self.syntax.set(Lever::NegationBeforeVerb, before);
            }
        }
        self.syntax.alignment = self.alignment();
    }

    /// The alignment that case and agreement show.
    pub(super) fn alignment(&self) -> Alignment {
        let case = |gram: &str| {
            [Category::Case, Category::PronounCase].iter().any(|c| {
                self.system(*c)
                    .is_some_and(|s| s.values.iter().any(|g| g.0 == gram))
            })
        };
        if case("ERG") {
            Alignment::Ergative
        } else if case("ACC") || self.system(Category::Agreement).is_some() {
            Alignment::Accusative
        } else {
            Alignment::Neutral
        }
    }

    /// Brings the changes of stem that the parent had up to date with the
    /// laws. One that no longer shows is no mark any more.
    pub(super) fn follow_stem_changes(&mut self) {
        for i in 0..self.exponents.len() {
            if self.exponents[i].live && self.exponents[i].stem_change().is_some() {
                let now = self.stem_change(i);
                self.exponents[i].info.process =
                    now.map(|(place, pairs)| Process::StemChange { place, pairs });
            }
        }
    }
}

/// The unmarked value of a category, if the language has it.
fn first_of(systems: &[CategorySystem], category: Category) -> Option<Gram> {
    let system = systems.iter().find(|s| s.category == category);
    system.and_then(|s| s.values.first().cloned())
}
