//! Naming the languages, the regions and the people, once the whole family exists, so
//! that no two names are alike.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::data::Catalogue;
use crate::edit::edit_distance;
use crate::family::{Each, Family, Node};
use crate::grammar::terms::{Category, Host};
use crate::language::Language;
use crate::lexicon::catalogue::{AffixUse, ConceptId, Gram};
use crate::lexicon::formation::{self, Parts};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{Lexeme, LexemeId, Lexicon};
use crate::phonology::orthography::Orthography;
use crate::phonology::word::Word;
use crate::rng::{Seed, Stream};
use crate::tree::{FamilyData, NamingData};
use crate::world::culture::Culture;
use crate::world::{Event, Holder, PlaceName, RegionId, World};

/// What somebody may be called.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PersonalName {
    /// What it is made of: a word, or a modifier and the word it modifies.
    pub meaning: Vec<ConceptId>,
    pub form: Word,
    /// Romanized.
    pub name: String,
    /// Whether the parent language had a name of the same meaning.
    pub inherited: bool,
}

/// What a language is named after. All but the first are names that its
/// students gave it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NameSource {
    /// Its own word for this.
    Word(ConceptId),
    /// The land where it was spoken. `own` if the name is the genitive of the
    /// land's in the language that this is from, and else it is English.
    Land { land: RegionId, own: bool },
    /// The realm that its speakers ruled, in the same way.
    Realm { own: bool },
    /// The kind of land that its speakers moved to: its own words for that
    /// and for "language".
    Settlers(Vec<ConceptId>),
    /// Two of its descendants, by node id, with the beginnings of whose names
    /// it begins and ends.
    Blend([String; 2]),
    /// Two of its descendants, by node id, the first in a combining form of
    /// its own making, as Indo-European.
    Combined([String; 2]),
    /// Its one living descendant, by node id, of which it is an older stage.
    Stage { language: String },
}

/// What a language is called.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageName {
    /// Romanized.
    pub name: String,
    /// `None` if it has no word for anything a language is named after.
    pub after: Option<NameSource>,
}

/// The names that the languages have, and those that their speakers bear.
/// The names of places and states are the world's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    /// Of every language, of the family or not.
    pub languages: Each<LanguageName>,
    /// Of the speakers of each language of the family.
    pub people: Each<Vec<PersonalName>>,
    /// Every name so far, of languages and lands alike.
    taken: BTreeSet<String>,
}

/// A language's name in print: that of the proto-language has "Proto-" before
/// it, since the bare name is the family's.
#[must_use]
pub fn printed(name: &str, root: bool) -> String {
    if root {
        format!("Proto-{name}")
    } else {
        name.to_owned()
    }
}

/// The languages to name things in, with the spelling of each.
#[derive(Clone, Copy)]
struct Known<'a> {
    family: &'a Family,
    spelling: &'a Each<Orthography>,
}

impl<'a> Known<'a> {
    /// The words of a language, and how they are spelled.
    fn words(self, id: &str) -> Option<(&'a Lexicon, &'a Orthography)> {
        let language = self.family.language(id)?;
        Some((&language.lexicon, self.spelling.get(id)?))
    }

    /// The spelling of a word made of a modifier and a head, as the language
    /// `id` makes compounds.
    fn compound(
        self,
        cat: &Catalogue,
        id: &str,
        [modifier, head]: [&ConceptId; 2],
    ) -> Option<(String, Vec<ConceptId>)> {
        let word = compound(cat, self.family.language(id)?, modifier, head)?;
        let name = self.spelling.get(id)?.spell_name(&word);
        Some((name, vec![modifier.clone(), head.clone()]))
    }
}

/// Roman numerals for telling apart languages that would share a name.
fn roman(n: usize) -> String {
    const NUMERALS: [&str; 9] = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    NUMERALS
        .get(n.wrapping_sub(2))
        .map_or_else(|| n.to_string(), |s| (*s).to_owned())
}

/// The letters of a name without capitals and accents: a reader who sees
/// Pjẹ́npū̀ñ and Pjẹ́npų̈̄̀ in running text reads Pjenpun and Pjenpu.
#[must_use]
pub fn letters(name: &str) -> Vec<char> {
    let bare = name.nfd().filter(|c| !is_combining_mark(*c));
    bare.flat_map(char::to_lowercase).collect()
}

/// Whether two names can be told apart: at least `min` letters must change to
/// turn one into the other, or all of them where the names are shorter.
fn unlike(a: &str, b: &str, min: usize) -> bool {
    apart(&letters(a), &letters(b), min)
}

/// The same for names as their letters.
fn apart(a: &[char], b: &[char], min: usize) -> bool {
    edit_distance(a, b) >= min.min(a.len().max(b.len())).max(1)
}

/// Whether a reader would take a name for that of a real language: Tàmíl for
/// Tamil. One letter's difference is enough only in a short name.
#[must_use]
pub fn is_real(name: &str, naming: &NamingData) -> bool {
    let name = letters(name);
    let min = |real: &str| if real.chars().count() < 5 { 1 } else { 2 };
    let mut real = naming.real.iter();
    real.any(|r| !apart(&name, &letters(r), min(r)))
}

/// A name unlike every name in `taken`, with its meaning: a language's own
/// word for the first of `concepts` that gives one of enough letters, or else
/// a shorter one, or failing that the first such word with a numeral.
fn name_for<'a>(
    concepts: impl Iterator<Item = &'a ConceptId>,
    naming: &NamingData,
    (lexicon, orthography): (&Lexicon, &Orthography),
    taken: &BTreeSet<String>,
) -> (String, Vec<ConceptId>) {
    let names: Vec<(String, Vec<ConceptId>)> = concepts
        .filter_map(|c| Some((c, lexicon.for_concept(&c.0)?)))
        .map(|(c, l)| (orthography.spell_name(&l.form), vec![c.clone()]))
        .filter(|(n, _)| !is_real(n, naming))
        .collect();
    let unlike = |n: &String| taken.iter().all(|t| unlike(n, t, naming.min_distance));
    let long = |n: &String| letters(n).len() >= naming.min_letters;
    let mut free = names.iter().filter(|(n, _)| unlike(n)).peekable();
    let first = free.peek().copied();
    if let Some(n) = free.find(|(n, _)| long(n)).or(first) {
        return n.clone();
    }
    let first = names.first().cloned();
    let (base, meaning) = first.unwrap_or_else(|| ("Language".to_owned(), Vec::new()));
    let numbered = (2..)
        .map(|k| format!("{base} {}", roman(k)))
        .find(|n| !taken.contains(n));
    (numbered.unwrap_or(base), meaning)
}

/// Whether a land, a state or a language may have a name: it is unlike every
/// name in `taken` and that of every real language.
fn is_free(name: &str, naming: &NamingData, taken: &BTreeSet<String>) -> bool {
    let known = taken.iter().all(|t| unlike(name, t, naming.min_distance));
    known && !is_real(name, naming)
}

/// The names of the languages while they are being given.
struct Naming<'a> {
    cat: &'a Catalogue,
    known: Known<'a>,
    /// Every name so far, of languages and lands alike.
    taken: BTreeSet<String>,
    languages: Each<LanguageName>,
    /// The languages that something written is left of.
    written: BTreeSet<String>,
}

impl Naming<'_> {
    /// Names a language by its own word.
    fn by_word(&mut self, id: &str) {
        let Some(own) = self.known.words(id) else {
            return;
        };
        let naming = &self.cat.family.naming;
        let (name, meaning) = name_for(naming.concepts.iter(), naming, own, &self.taken);
        self.taken.insert(name.clone());
        let after = meaning.into_iter().next().map(NameSource::Word);
        let name = LanguageName { name, after };
        self.languages.insert(id.to_owned(), name);
    }

    /// Names the proto-language, whose word names the family, and the
    /// attested languages, so that no two names are alike.
    fn languages(&mut self) {
        for n in self.known.family.root.nodes() {
            if n.history.is_none() || n.children.is_empty() {
                self.by_word(&n.id);
            }
        }
    }

    /// Names the ancestors of the branches. Nobody knows what their speakers
    /// called them, so all of these names are given by their students.
    fn ancestors(&mut self, seed: Seed, world: &World) {
        let nodes = self.known.family.root.nodes();
        let ancestors: Vec<&Node> = nodes
            .into_iter()
            .filter(|n| n.history.is_some() && !n.children.is_empty())
            .collect();
        // Of two older stages of one language the later is the nearer to it.
        let mut others: Vec<&Node> = Vec::new();
        for n in ancestors.into_iter().rev() {
            if !self.older_stage(n) {
                others.push(n);
            }
        }
        let mut used: BTreeSet<RegionId> = BTreeSet::new();
        for n in others.into_iter().rev() {
            self.ancestor(seed, world, n, &mut used);
        }
    }

    /// Gives a language a name, if no other has it.
    fn give(&mut self, id: &str, name: String, after: NameSource) -> bool {
        let free = self.taken.insert(name.clone());
        if free {
            let after = Some(after);
            self.languages
                .insert(id.to_owned(), LanguageName { name, after });
        }
        free
    }

    /// Names an ancestor with a single living descendant as an older stage
    /// of that: Ancient Greek, or Pre-Germanic if nothing written is left of
    /// it. Returns whether it could.
    fn older_stage(&mut self, n: &Node) -> bool {
        let below = n.nodes();
        let mut living = below
            .iter()
            .filter(|x| x.children.is_empty() && x.date_bp == 0);
        let (Some(only), None) = (living.next(), living.next()) else {
            return false;
        };
        let Some(modern) = self.languages.get(&only.id) else {
            return false;
        };
        let ancient = n.date_bp >= self.cat.family.ancestor_names.ancient_years;
        let stage = match (self.written.contains(&n.id), ancient) {
            (false, _) => "Pre-",
            (true, true) => "Ancient ",
            (true, false) => "Old ",
        };
        let name = format!("{stage}{}", modern.name);
        let language = only.id.clone();
        self.give(&n.id, name, NameSource::Stage { language })
    }

    /// Names an ancestor with several living descendants in one of the ways
    /// that are open, or by its own word if none is.
    fn ancestor(&mut self, seed: Seed, world: &World, n: &Node, used: &mut BTreeSet<RegionId>) {
        let data = &self.cat.family.ancestor_names;
        let home = world.people(&n.id).map(|p| p.home);
        let land = home.filter(|h| !used.contains(h)).and_then(|h| {
            let (name, own) = self.of_place(&n.id, world.region(h)?.named.as_ref()?)?;
            Some((name, NameSource::Land { land: h, own }))
        });
        let realm = world.realm_of(&n.id).and_then(|r| {
            let (name, own) = self.of_place(
                &n.id,
                &PlaceName {
                    name: r.name.clone()?,
                    meaning: r.meaning.clone(),
                    named_in: r.ruler.clone(),
                },
            )?;
            Some((name, NameSource::Realm { own }))
        });
        let ways = [
            (data.realm, realm),
            (data.settlers, self.settlers(world, n)),
            (data.land, land),
            (data.blend, self.blend(n)),
            (data.combined, self.combined(n)),
        ];
        let weights = ways
            .each_ref()
            .map(|(w, way)| if way.is_some() { *w } else { 0 });
        let mut rng = Stream::derive(seed, "names/ancestors", &n.id);
        for i in rng.weighted_sample_indices(&weights, ways.len()) {
            let Some((name, after)) = ways.get(i).and_then(|w| w.1.clone()) else {
                continue;
            };
            let land = match after {
                NameSource::Land { land, .. } => Some(land),
                _ => None,
            };
            if !is_real(&name, &self.cat.family.naming) && self.give(&n.id, name, after) {
                used.extend(land);
                return;
            }
        }
        self.by_word(&n.id);
    }

    /// The name of a language after that of a place, and whether it is the
    /// genitive of that in the language it is from, or else English. Only a
    /// language that is not known from writing has an English one.
    fn of_place(&self, id: &str, place: &PlaceName) -> Option<(String, bool)> {
        let family = &self.cat.family;
        let own = self
            .genitive_of(place)
            .filter(|n| !is_real(n, &family.naming) && !self.taken.contains(n));
        let own = own.map(|n| (n, true));
        own.or_else(|| {
            let common = !self.written.contains(id);
            let name = common.then(|| after_place(family, &place.name))??;
            Some((name, false))
        })
    }

    /// "Of the place", in the language that its name is from.
    fn genitive_of(&self, place: &PlaceName) -> Option<String> {
        let lang = self.known.family.language(&place.named_in)?;
        let spelling = self.known.spelling.get(&place.named_in)?;
        let head = lang.lexicon.for_concept(&place.meaning.last()?.0)?;
        let noun = match place.meaning.as_slice() {
            [modifier, head_is] => Lexeme {
                // Its head's class, but no irregular forms.
                id: LexemeId(u32::MAX),
                form: compound(self.cat, lang, modifier, head_is)?,
                ..head.clone()
            },
            _ => head.clone(),
        };
        // One told apart by a numeral is not the word alone.
        if spelling.spell_name(&noun.form) != place.name {
            return None;
        }
        let name = spelling.spell_name(&genitive(self.cat, lang, &noun)?);
        // An accent alone would not tell the language from the place.
        (letters(&name) != letters(&place.name)).then_some(name)
    }

    /// "Coast language", for one whose speakers left another kind of land for
    /// the coast, in its own words.
    fn settlers(&self, world: &World, n: &Node) -> Option<(String, NameSource)> {
        let data = &self.cat.family.ancestor_names;
        let mut moves = world.events.iter().flat_map(|e| match &e.event {
            Event::Split { migrations, .. } => migrations.as_slice(),
            _ => &[],
        });
        let path = &moves.find(|m| m.language == n.id)?.path;
        let terrain = |r: &RegionId| world.region(*r).map(|r| r.terrain);
        let (from, to) = (terrain(path.first()?)?, terrain(path.last()?)?);
        if from == to {
            return None;
        }
        let min = self.cat.family.naming.min_distance;
        let lands = data.lands.get(&to)?.iter();
        let mut pairs = lands.flat_map(|l| data.tongues.iter().map(move |t| [l, t]));
        pairs.find_map(|pair| {
            let (name, meaning) = self.known.compound(self.cat, &n.id, pair)?;
            let free = self.taken.iter().all(|t| unlike(&name, t, min));
            free.then_some((name, NameSource::Settlers(meaning)))
        })
    }

    /// A descendant in the first branch of an ancestor and one in its last,
    /// living ones if there are any.
    fn far_apart(n: &Node) -> Option<[String; 2]> {
        let leaf = |n: &Node| -> Option<String> {
            let below = n.nodes();
            let leaves = || below.iter().filter(|x| x.children.is_empty());
            let living = leaves().find(|x| x.date_bp == 0);
            Some(living.or_else(|| leaves().next())?.id.clone())
        };
        Some([leaf(n.children.first()?)?, leaf(n.children.last()?)?])
    }

    /// The word that a language has for a name, and how it is spelled.
    fn own_word(&self, id: &str) -> Option<(&Word, &Orthography)> {
        let Some(NameSource::Word(c)) = &self.languages.get(id)?.after else {
            return None;
        };
        let (lexicon, orthography) = self.known.words(id)?;
        Some((&lexicon.for_concept(&c.0)?.form, orthography))
    }

    /// The names of two descendants as one word, as Indo-European: the first
    /// is made into an adjective in its own language. Only a language that has
    /// a suffix for that, and in whose compounds the first word modifies the
    /// second, has such a form to give.
    fn combined(&self, n: &Node) -> Option<(String, NameSource)> {
        let [a, b] = Self::far_apart(n)?;
        [[a.clone(), b.clone()], [b, a]]
            .into_iter()
            .find_map(|ids| {
                let form = self.combining_form(&ids[0])?;
                let second = &self.languages.get(&ids[1])?.name;
                // A name told apart by a numeral is no part of another.
                let whole = !second.contains(' ');
                whole.then(|| (format!("{form}-{second}"), NameSource::Combined(ids)))
            })
    }

    /// The name of a language as the first part of another name: Indo-.
    fn combining_form(&self, id: &str) -> Option<String> {
        let language = self.known.family.language(id)?;
        let formation = &language.formation;
        let affix = formation.affix(AffixUse::Having)?;
        if !formation.head_last || !affix.suffix {
            return None;
        }
        let (word, orthography) = self.own_word(id)?;
        let form = formation::derive(&FormMaker::of(self.cat, language), affix, word)?;
        let most = self.cat.family.ancestor_names.combining_syllables;
        (form.len() <= most).then(|| orthography.spell_name(&form))
    }

    /// The beginnings of the names of two descendants, put together.
    fn blend(&self, n: &Node) -> Option<(String, NameSource)> {
        let ids = Self::far_apart(n)?;
        // The whole of a short name is no beginning.
        let start = |id: &String| -> Option<(Word, &Orthography)> {
            let (word, orthography) = self.own_word(id)?;
            let kept = word.len().div_ceil(2).min(2);
            let syllables = word.syllables.iter().take(kept).cloned().collect();
            let word = Word {
                syllables,
                stress: None,
                secondary: Vec::new(),
            };
            Some((word, orthography))
        };
        let ((a, first), (b, second)) = (start(&ids[0])?, start(&ids[1])?);
        let name = first.spell_name(&a) + &second.spell(&b);
        let long = letters(&name).len() >= self.cat.family.ancestor_names.blend_letters;
        let min = self.cat.family.naming.min_distance;
        let free = self.taken.iter().all(|t| unlike(&name, t, min));
        (long && free).then_some((name, NameSource::Blend(ids)))
    }
}

/// The name of a language after that of a place, in English: Common Slavic.
/// English adds to it only a word of its own, never a suffix, which would pass
/// for one of the invented language. `None` for a place told apart by a
/// numeral, or one that has the name of a real language.
fn after_place(family: &FamilyData, place: &str) -> Option<String> {
    let before = &family.ancestor_names.after_place;
    let fits = !place.contains(' ') && !is_real(place, &family.naming);
    fits.then(|| format!("{before} {place}"))
}

/// A noun in the genitive singular, if its language marks that on the noun
/// itself.
fn genitive(cat: &Catalogue, lang: &Language, noun: &Lexeme) -> Option<Word> {
    let grammar = &lang.grammar;
    let mut spec: Vec<(Category, Gram)> = Vec::new();
    for system in grammar.morphology.host_categories(Host::Noun) {
        let has = |g: &str| system.values.iter().find(|v| v.0 == g);
        let value = match system.category {
            Category::Case => Some(has("GEN")?),
            Category::Number => has("SG"),
            _ => None,
        };
        spec.push((system.category, value.or(system.values.first())?.clone()));
    }
    if !spec.iter().any(|(c, _)| *c == Category::Case) {
        return None;
    }
    // A word with a sample paradigm has the form given there.
    let paradigms = grammar.paradigms.iter();
    let shown = paradigms
        .filter(|p| p.lexeme == noun.id && p.host == Host::Noun)
        .flat_map(|p| &p.cells)
        .find(|c| c.grams.iter().eq(spec.iter().map(|(_, g)| g)))
        .cloned();
    let cell = shown.unwrap_or_else(|| {
        let maker = FormMaker::of(cat, lang);
        (grammar.morphology).inflect(&maker, noun, "", Host::Noun, &spec)
    });
    match cell.words.as_slice() {
        [word] => Some(word.clone()),
        _ => None,
    }
}

/// A word of `lang` made of a modifier and a head, as it makes compounds.
fn compound(
    cat: &Catalogue,
    lang: &Language,
    modifier: &ConceptId,
    head: &ConceptId,
) -> Option<Word> {
    let word = |c: &ConceptId| lang.lexicon.for_concept(&c.0).map(|l| l.id);
    let (modifier, head) = (word(modifier)?, word(head)?);
    if modifier == head {
        return None;
    }
    let head_last = lang.formation.head_last;
    let (first, second) = if head_last {
        (modifier, head)
    } else {
        (head, modifier)
    };
    let parts = Parts::Compound {
        first,
        second,
        head_last,
    };
    let maker = FormMaker::of(cat, lang);
    let word = formation::compose(&maker, &lang.formation, &lang.lexicon, parts)?;
    (word.len() <= cat.formation.longest).then_some(word)
}

/// Names each region that the family ever held by the words of the first of
/// its peoples to live there, unlike every name in `taken`. Homes are named
/// before other lands.
fn name_regions(
    seed: Seed,
    cat: &Catalogue,
    world: &mut World,
    known: Known<'_>,
    taken: &mut BTreeSet<String>,
) {
    let data = &cat.family.place_names;
    let root = &known.family.root;
    let naming = &cat.family.naming;
    // Of peoples that came at once, the ones higher in the tree go first: an
    // id has a letter for each branch above it.
    let mut nodes = root.nodes();
    let came = |n: &Node| n.history.as_ref().map_or(u32::MAX, |h| h.start_bp);
    nodes.sort_by_key(|n| (std::cmp::Reverse(came(n)), n.id.len()));
    let homes = nodes
        .iter()
        .filter_map(|n| Some((*n, world.people(&n.id)?.home)));
    let others = world.holdings.iter().filter_map(|h| match &h.folk.who {
        Holder::Speakers { language } => Some((root.find(language)?, h.region)),
        _ => None,
    });
    let first = |r: RegionId| {
        let mut all = world.holdings.iter().filter(|h| h.region == r);
        all.find_map(|h| match &h.folk.who {
            Holder::Speakers { language } => Some(language.as_str()),
            _ => None,
        })
    };
    let settled: Vec<(&Node, RegionId)> = homes
        .chain(others)
        .filter(|(n, r)| first(*r) == Some(&n.id))
        .collect();
    for (n, home) in settled {
        let Some(region) = world.regions.get_mut(home.0) else {
            continue;
        };
        if region.named.is_some() {
            continue;
        }
        let Some(land) = cat.world.terrains.get(&region.terrain) else {
            continue;
        };
        let Some(own) = known.words(&n.id) else {
            continue;
        };
        let mut rng = Stream::derive(seed, "names/places", &format!("{}/{}", n.id, home.0));
        let mut described: Vec<[&ConceptId; 2]> = Vec::new();
        if rng.chance(data.described) {
            let modifiers = data.modifiers.iter();
            described.extend(modifiers.flat_map(|m| land.names.iter().map(move |h| [m, h])));
            rng.shuffle(&mut described);
        }
        let mut found = described.into_iter().filter_map(|pair| {
            let found = known.compound(cat, &n.id, pair)?;
            is_free(&found.0, naming, taken).then_some(found)
        });
        let (name, meaning) = found
            .next()
            .unwrap_or_else(|| name_for(land.names.iter(), naming, own, taken));
        taken.insert(name.clone());
        region.named = Some(PlaceName {
            name,
            meaning,
            named_in: n.id.clone(),
        });
    }
}

/// Names the regions where no people of the family lived and none that it
/// knows by name: each has the name its nearest neighbours of the family gave
/// it, a plain word if one is left and a compound if not.
fn name_other_regions(
    cat: &Catalogue,
    world: &mut World,
    known: Known<'_>,
    taken: &mut BTreeSet<String>,
) {
    let naming = &cat.family.naming;
    for i in 0..world.regions.len() {
        if world.regions[i].named.is_some() {
            continue;
        }
        let ways = world.ways(&cat.world, RegionId(i));
        // The earliest of the nearest.
        let nearest = (world.peoples.iter()).min_by_key(|p| ways.get(&p.home).map(|w| w.0));
        let namer = nearest.map(|p| p.language.clone());
        let namer = namer.filter(|id| known.family.root.find(id).is_some());
        let own = namer.and_then(|id| Some((known.words(&id)?, id)));
        let land = cat.world.terrains.get(&world.regions[i].terrain);
        let (Some((own, namer)), Some(land)) = (own, land) else {
            continue;
        };
        let (lexicon, orthography) = own;
        let plain = land.names.iter().filter_map(|c| {
            let word = &lexicon.for_concept(&c.0)?.form;
            Some((orthography.spell_name(word), vec![c.clone()]))
        });
        let modifiers = cat.family.place_names.modifiers.iter();
        let described = modifiers.flat_map(|m| land.names.iter().map(move |h| [m, h]));
        let described = described.filter_map(|pair| known.compound(cat, &namer, pair));
        let (name, meaning) = plain
            .chain(described)
            .find(|(n, _)| is_free(n, naming, taken))
            .unwrap_or_else(|| name_for(land.names.iter(), naming, own, taken));
        taken.insert(name.clone());
        let region = &mut world.regions[i];
        region.named = Some(PlaceName {
            name,
            meaning,
            named_in: namer,
        });
    }
}

/// The names people bear, each language keeping most of its parent's and
/// saying them in its own words.
fn name_people(
    seed: Seed,
    cat: &Catalogue,
    (node, spelling): (&Node, &Each<Orthography>),
    parent: &[Vec<ConceptId>],
    out: &mut Each<Vec<PersonalName>>,
) {
    let Some(orthography) = spelling.get(&node.id) else {
        return;
    };
    let data = &cat.family.personal_names;
    let mut rng = Stream::derive(seed, "names/people", &node.id);
    let lang = &node.language;
    let years = (node.history.as_ref()).map_or(0, |h| h.start_bp.saturating_sub(h.end_bp));
    let say = |meaning: &[ConceptId]| match meaning {
        [m, h] => compound(cat, lang, m, h),
        [h] => Some(lang.lexicon.for_concept(&h.0)?.form.clone()),
        _ => None,
    };
    let mut names: Vec<PersonalName> = Vec::new();
    let mut add = |meaning: Vec<ConceptId>, inherited: bool| {
        let Some(form) = say(&meaning) else { return };
        let name = orthography.spell_name(&form);
        if names.iter().all(|n| n.name != name && n.meaning != meaning) {
            names.push(PersonalName {
                meaning,
                form,
                name,
                inherited,
            });
        }
    };
    for meaning in parent {
        let lost = data.lost_per_millennium;
        if !rng.chance(lost.scaled(u64::from(years), 1000)) {
            add(meaning.clone(), true);
        }
    }
    // A language may lack the words for some, or say two alike.
    for _ in 0..data.count * 4 {
        let modifier = rng.choose(&data.modifiers);
        let head = rng.choose(&data.heads);
        let simple = rng.chance(data.simple);
        let modifier = modifier.filter(|_| !simple);
        add(modifier.into_iter().chain(head).cloned().collect(), false);
    }
    names.truncate(data.count);
    let meanings: Vec<Vec<ConceptId>> = names.iter().map(|n| n.meaning.clone()).collect();
    out.insert(node.id.clone(), names);
    for c in &node.children {
        name_people(seed, cat, (c, spelling), &meanings, out);
    }
}

/// What the speakers of a language call a state, and what that means: two of
/// their words where it is a compound that their language would make, and one
/// where it is not or where how the language makes compounds is unknown.
/// `None` if the language is neither of the family nor a known one.
fn title(
    cat: &Catalogue,
    rng: &mut Stream,
    language: &str,
    known: Known<'_>,
    taken: &BTreeSet<String>,
) -> Option<(String, Vec<ConceptId>)> {
    let data = &cat.family.realm_names;
    let naming = &cat.family.naming;
    let mut heads: Vec<&ConceptId> = data.heads.iter().collect();
    rng.shuffle(&mut heads);
    let own = known.words(language)?;
    let compounded = known.family.root.find(language).and_then(|n| {
        let modifiers = data.modifiers.iter();
        let mut pairs: Vec<[&ConceptId; 2]> = modifiers
            .flat_map(|m| heads.iter().map(move |h| [m, *h]))
            .collect();
        rng.shuffle(&mut pairs);
        pairs.into_iter().find_map(|pair| {
            let found = known.compound(cat, &n.id, pair)?;
            is_free(&found.0, naming, taken).then_some(found)
        })
    });
    Some(compounded.unwrap_or_else(|| name_for(heads.into_iter(), naming, own, taken)))
}

/// Names each realm in the words of its rulers.
fn name_realms(
    seed: Seed,
    cat: &Catalogue,
    world: &mut World,
    known: Known<'_>,
    taken: &mut BTreeSet<String>,
) {
    for realm in &mut world.realms {
        let mut rng = Stream::derive(seed, "names/realms", &realm.ruler);
        let Some((name, meaning)) = title(cat, &mut rng, &realm.ruler, known, taken) else {
            continue;
        };
        taken.insert(name.clone());
        realm.name = Some(name);
        realm.meaning = meaning;
    }
}

/// Names the states of today: in the language of the state; after its
/// capital's land where nothing is known of that language; and as its
/// nearest known people call it where the capital is beyond the map. One
/// that has been a realm keeps its name.
fn name_states(
    seed: Seed,
    cat: &Catalogue,
    world: &mut World,
    known: Known<'_>,
    taken: &mut BTreeSet<String>,
) {
    let mut states = std::mem::take(&mut world.states);
    for (k, state) in states.iter_mut().enumerate() {
        if let Some(r) = (state.realm.as_ref()).and_then(|r| world.realm_of(r)) {
            state.named = r.name.clone().map(|name| PlaceName {
                name,
                meaning: r.meaning.clone(),
                named_in: r.ruler.clone(),
            });
            continue;
        }
        let capital = state.capital.and_then(|c| world.region(c));
        if let (None, Some(land)) = (state.language(), capital) {
            state.named.clone_from(&land.named);
            continue;
        }
        let speaks = |r: RegionId| match &world.holder(r, 0)?.who {
            Holder::Speakers { language } => Some(language.clone()),
            Holder::Outside { family, .. } => Some(family.clone()),
            Holder::Unknown { .. } => None,
        };
        let inside: Vec<RegionId> = state.today().collect();
        let beside = inside.iter().flat_map(|r| world.neighbours(*r));
        let all = (0..world.regions.len()).map(RegionId);
        let near = inside.iter().copied().chain(beside).chain(all);
        let own = state.language().map(str::to_owned);
        let Some(language) = own.or_else(|| near.into_iter().find_map(speaks)) else {
            continue;
        };
        let mut rng = Stream::derive(seed, "names/states", &k.to_string());
        if let Some((name, meaning)) = title(cat, &mut rng, &language, known, taken) {
            taken.insert(name.clone());
            state.named = Some(PlaceName {
                name,
                meaning,
                named_in: language,
            });
        }
    }
    world.states = states;
}

/// Names the culture of the first people after its first site, by a word of
/// whoever lives there today. Where nothing is known of their language it
/// keeps the name it has.
fn name_culture(
    cat: &Catalogue,
    world: &mut World,
    known: Known<'_>,
    taken: &mut BTreeSet<String>,
) {
    let Some(site) = (world.culture.as_ref()).and_then(|c| c.sites.first()) else {
        return;
    };
    let here = match world.owners(0).get(site.cell.0).copied().flatten() {
        Some(Holder::Speakers { language }) => language.clone(),
        Some(Holder::Outside { family, .. }) => family.clone(),
        _ => return,
    };
    let Some(own) = known.words(&here) else {
        return;
    };
    let concepts = cat.world.culture.site_names.iter();
    let (name, meaning) = name_for(concepts, &cat.family.naming, own, taken);
    // Without a word for any of them there is nothing to name it by.
    if let Some(culture) = world.culture.as_mut().filter(|_| !meaning.is_empty()) {
        taken.insert(name.clone());
        culture.name = format!("{name} culture");
        culture.type_site = Some(PlaceName {
            name,
            meaning,
            named_in: here,
        });
    }
}

/// Names the languages, those of the family first, then the regions they
/// lived in and the realms they ruled, and last their speakers. The land of
/// another people has its own name for it. The names of places and states go
/// into the world, and the others are returned. Those of the ancestors of the
/// branches come later ([`name_ancestors`]).
pub(crate) fn name_all(
    seed: Seed,
    cat: &Catalogue,
    family: &Family,
    spelling: &Each<Orthography>,
    world: &mut World,
) -> Names {
    let known = Known { family, spelling };
    let naming = &cat.family.naming;
    let mut given = Naming {
        cat,
        known,
        taken: BTreeSet::new(),
        languages: Each::new(),
        written: BTreeSet::new(),
    };
    given.languages();
    for l in &family.outsiders {
        given.by_word(&l.id);
    }
    name_regions(seed, cat, world, known, &mut given.taken);
    for l in &family.outsiders {
        let home = world.people(&l.id).map(|p| p.home);
        let Some(region) = home.and_then(|h| world.regions.get_mut(h.0)) else {
            continue;
        };
        let Some(own) = known.words(&l.id) else {
            continue;
        };
        let land = cat.world.terrains.get(&region.terrain);
        let concepts = land.into_iter().flat_map(|t| &t.names);
        let (name, meaning) = name_for(concepts, naming, own, &given.taken);
        given.taken.insert(name.clone());
        region.named = Some(PlaceName {
            name,
            meaning,
            named_in: l.id.clone(),
        });
    }
    name_realms(seed, cat, world, known, &mut given.taken);
    let Naming {
        mut taken,
        languages,
        ..
    } = given;
    name_other_regions(cat, world, known, &mut taken);
    let by_site = |c: &mut Culture| std::mem::take(&mut c.by_site);
    if world.culture.as_mut().is_some_and(by_site) {
        name_culture(cat, world, known, &mut taken);
    }
    name_states(seed, cat, world, known, &mut taken);
    let mut people = Each::new();
    name_people(seed, cat, (&family.root, spelling), &[], &mut people);
    Names {
        languages,
        people,
        taken,
    }
}

/// Names the ancestors of the branches, after everything else: what they are
/// called depends on whether something `written` is left of them, and what is
/// written has the names of people and places in it.
pub(crate) fn name_ancestors(
    seed: Seed,
    cat: &Catalogue,
    (family, spelling): (&Family, &Each<Orthography>),
    world: &World,
    written: BTreeSet<String>,
    names: &mut Names,
) {
    let mut given = Naming {
        cat,
        known: Known { family, spelling },
        taken: std::mem::take(&mut names.taken),
        languages: std::mem::take(&mut names.languages),
        written,
    };
    given.ancestors(seed, world);
    names.taken = given.taken;
    names.languages = given.languages;
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{
        LanguageName, NameSource, NamingData, after_place, is_real, name_all, name_ancestors,
        unlike,
    };
    use crate::data::Catalogue;
    use crate::family::Node;
    use crate::generate::{orthographies, romanization};
    use crate::grow::grow;
    use crate::rng::Seed;

    /// Names the family of a seed as if of its branch `a` only the language
    /// `living` were alive, and gives the names of its ancestors.
    fn with_one_alive(date_bp: u32, written: bool) -> (String, Vec<(String, LanguageName)>) {
        fn kill(n: &mut Node, living: &str) {
            if n.children.is_empty() && n.id != living {
                n.date_bp = 500;
            }
            for c in &mut n.children {
                kill(c, living);
            }
        }
        let cat = Catalogue::load_default().expect("data loads");
        let seed = Seed(42);
        let mut growth = grow(seed, &cat);
        let branches = &mut growth.family.root.children;
        let branch = branches.iter_mut().find(|c| !c.children.is_empty());
        let branch = branch.expect("a branch that split");
        branch.date_bp = date_bp;
        let below = branch.nodes();
        let living = below.iter().find(|n| n.children.is_empty());
        let living = living.expect("a leaf").id.clone();
        kill(branch, &living);
        let ids: Vec<String> = (branch.nodes().iter())
            .filter(|n| !n.children.is_empty() && n.find(&living).is_some())
            .map(|n| n.id.clone())
            .collect();
        let romanization = romanization(seed, &cat, &growth.family);
        let spelling = orthographies(&romanization, &growth.family);
        let mut names = name_all(seed, &cat, &growth.family, &spelling, &mut growth.world);
        let all = |n: &Node| n.nodes().iter().map(|n| n.id.clone()).collect();
        let written = if written {
            all(&growth.family.root)
        } else {
            BTreeSet::new()
        };
        let of = (&growth.family, &spelling);
        name_ancestors(seed, &cat, of, &growth.world, written, &mut names);
        let living = names.languages[&living].name.clone();
        let of = |id: String| names.languages.remove(&id).map(|n| (id, n));
        (living, ids.into_iter().filter_map(of).collect())
    }

    /// An ancestor with one living descendant is an older stage of it:
    /// ancient from a thousand years on, and only old before that, or neither
    /// if nothing written is left of it.
    #[test]
    fn an_ancestor_of_one_living_language_is_its_older_stage() {
        for (date_bp, written, stage) in [
            (1000, true, "Ancient "),
            (999, true, "Old "),
            (1000, false, "Pre-"),
        ] {
            let (living, ancestors) = with_one_alive(date_bp, written);
            let (_, last) = ancestors.last().expect("an ancestor");
            assert_eq!(last.name, format!("{stage}{living}"));
            assert!(matches!(last.after, Some(NameSource::Stage { .. })));
        }
    }

    #[test]
    fn a_place_gives_a_language_its_name() {
        let cat = Catalogue::load_default().expect("data loads");
        let of = |place| after_place(&cat.family, place);
        assert_eq!(of("Korà").as_deref(), Some("Common Korà"));
        assert_eq!(of("Tàmíl"), None);
        assert_eq!(of("Tuk II"), None);
    }

    #[test]
    fn names_differ_by_letters_but_not_by_capitals_or_accents() {
        assert!(!unlike("Piémp", "piémp", 1));
        assert!(!unlike("Rumjak̓im", "Rúmjákím", 1));
        assert!(!unlike("Piémpun", "Piémpyn", 2));
        assert!(unlike("Piémpun", "Piémpyn", 1));
    }

    #[test]
    fn no_name_is_that_of_a_real_language() {
        let naming = NamingData {
            concepts: Vec::new(),
            min_distance: 3,
            min_letters: 3,
            real: ["Tamil", "Thai"].map(str::to_owned).to_vec(),
        };
        assert!(is_real("Tàmíl", &naming) && is_real("Tamily", &naming));
        assert!(is_real("Tháì", &naming));
        assert!(!is_real("Thaki", &naming) && !is_real("Tomul", &naming));
    }

    #[test]
    fn short_names_differ_in_every_letter() {
        assert!(unlike("Ma", "Bi", 3));
        assert!(!unlike("Ma", "Bá", 3));
    }
}
