//! `data/scholarship.toml`: the parts that scholars, places and works are
//! made of, and how many there are.

use serde::Deserialize;

use crate::reconstruction::catalogue::ReconstructionData;
use crate::rng::Probability;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScholarshipData {
    pub people: PeopleData,
    pub book: BookData,
    pub articles: ArticleData,
    pub places: PlaceData,
    pub romanization: RomanizationWeights,
    pub works: WorkData,
    pub titles: Titles,
    pub disputes: DisputeData,
    pub reconstruction: ReconstructionData,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleData {
    pub surname_starts: Vec<String>,
    pub surname_ends: Vec<String>,
    pub given: Vec<String>,
    pub career_years: u32,
    pub known_author: Probability,
    pub second_author: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BookData {
    pub year_min: u32,
    pub year_max: u32,
    pub study_min: u32,
    pub study_max: u32,
    pub claim_after: u32,
    pub reply_within: u32,
    pub cautious: u32,
    pub brisk: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RomanizationWeights {
    pub standard: u32,
    pub revised: u32,
    pub proposed: u32,
    pub earlier_min: u32,
    pub earlier_max: u32,
    pub modern_min: u32,
    pub modern_max: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceData {
    pub names: Vec<String>,
    pub affiliations: Vec<String>,
    pub presses: Vec<String>,
    pub journals: Vec<String>,
}

/// `[articles]`: where in a journal an article stands.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleData {
    /// The years from the first work on a family to a journal of its own.
    pub own_journal_after: u32,
    /// How many years older than that work another journal is.
    pub journal_age: [u32; 2],
    pub first_page: [u32; 2],
    /// Its pages after the first.
    pub length: [u32; 2],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkData {
    pub min: usize,
    pub max: usize,
    pub law_articles_per_ten_branches: usize,
    pub laws_per_article_max: u32,
    pub laws_per_description_max: u32,
    pub eponym: Probability,
    pub loan_works_max: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Titles {
    pub family: Vec<String>,
    pub proto: Vec<String>,
    pub vocabulary: Vec<String>,
    pub living: Vec<String>,
    pub extinct: Vec<String>,
    pub law: Vec<String>,
    pub loans: Vec<String>,
    pub writing: Vec<String>,
    pub romanization: Vec<String>,
    pub earlier_romanization: Vec<String>,
    pub claim: Vec<String>,
    pub reply: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisputeData {
    pub min_shared_laws: usize,
    pub max: usize,
    pub apart_years: u32,
}

impl ScholarshipData {
    /// Checks what the types cannot.
    pub fn validate(&self) -> Result<(), String> {
        let (p, b, l, t) = (&self.people, &self.book, &self.places, &self.titles);
        let lists = [
            ("surname_starts", &p.surname_starts),
            ("surname_ends", &p.surname_ends),
            ("given", &p.given),
            ("[places] names", &l.names),
            ("affiliations", &l.affiliations),
            ("presses", &l.presses),
            ("journals", &l.journals),
            ("[titles] family", &t.family),
            ("[titles] proto", &t.proto),
            ("[titles] vocabulary", &t.vocabulary),
            ("[titles] living", &t.living),
            ("[titles] extinct", &t.extinct),
            ("[titles] law", &t.law),
            ("[titles] loans", &t.loans),
            ("[titles] writing", &t.writing),
            ("[titles] romanization", &t.romanization),
            ("[titles] earlier_romanization", &t.earlier_romanization),
            ("[titles] claim", &t.claim),
            ("[titles] reply", &t.reply),
        ];
        if let Some((name, _)) = lists.iter().find(|(_, l)| l.is_empty()) {
            return Err(format!("{name} needs at least one entry"));
        }
        // Every work may need a scholar of its own, or two.
        if p.surname_starts.len() * p.surname_ends.len() < 4 * self.works.max {
            return Err("[people] has too few surnames for [works] max".to_owned());
        }
        // A journal without the family's name is there from the first.
        if l.journals.iter().all(|j| j.contains("{family}")) {
            return Err("[places] needs a journal of no one family".to_owned());
        }
        if b.year_min > b.year_max
            || b.study_min > b.study_max
            || b.study_min < b.claim_after + 10
            || b.reply_within < 2
            || b.year_min < b.study_max
            || b.cautious + b.brisk == 0
        {
            return Err("bad [book] numbers".to_owned());
        }
        let r = &self.romanization;
        if r.standard + r.revised + r.proposed == 0
            || r.earlier_min > r.earlier_max
            || r.earlier_min <= b.study_max
            || b.year_min <= r.earlier_max
            || r.modern_min == 0
            || r.modern_min > r.modern_max
            || r.modern_max + 2 > b.study_min
        {
            return Err("bad [romanization] numbers".to_owned());
        }
        if self.works.min > self.works.max || self.works.laws_per_article_max == 0 {
            return Err("bad [works] numbers".to_owned());
        }
        if self.disputes.min_shared_laws == 0 {
            return Err("[disputes] min_shared_laws must be at least 1".to_owned());
        }
        Ok(())
    }
}
