exec(open('../p1.py',encoding='utf8').read().split("sub('engine")[0])
sub('engine/src/phonology/segment.rs',[
("""    /// The vowel, if this is one.
    #[must_use]
    pub const fn vowel(self) -> Option<Vowel> {""","""    /// The same consonant long or short, if the engine models that.
    #[must_use]
    pub fn consonant_of_length(self, long: bool) -> Option<Self> {
        let c = Self::Consonant(Consonant {
            long,
            ..self.consonant()?
        });
        c.is_valid().then_some(c)
    }

    /// The vowel, if this is one.
    #[must_use]
    pub const fn vowel(self) -> Option<Vowel> {"""),
("""/// How unlike two sounds are,""","""/// Whether two sounds are the same consonant, each long or short.
#[must_use]
pub fn is_like_consonant(a: Segment, b: Segment) -> bool {
    let short = |s: Segment| s.consonant().map(|c| Consonant { long: false, ..c });
    short(a).is_some_and(|c| Some(c) == short(b))
}

/// How unlike two sounds are,"""),
])
sub('engine/src/history/form.rs',[
("use crate::phonology::segment::Segment;\n","use crate::phonology::segment::{Segment, is_like_consonant};\n"),
("use crate::phonology::rule::{Carrier, Frame,","use crate::phonology::rule::{Carrier, Edge, Frame,"),
("""    /// The parent's segment this one descends from; `None` if inserted.
    pub origin""","""    /// Whether the next sound was the same consonant as this one before any
    /// law. Such a pair stands where two parts of a word meet, as in English
    /// *bookcase*, and is no long consonant.
    pub seam: bool,
    /// The parent's segment this one descends from; `None` if inserted.
    pub origin"""),
("""            morph: self.morph,
            origin: self.origin,""","""            morph: self.morph,
            seam: self.seam,
            origin: self.origin,"""),
("""            morph: right.or(left).map_or(NO_MORPH, |u| u.morph),
""","""            morph: right.or(left).map_or(NO_MORPH, |u| u.morph),
            seam: false,
"""),
("""        let [a, b] = [first.morph, second.morph];
        [Self { morph: a, ..second }, Self { morph: b, ..first }]
""","""        let place = |of: Self, sound: Self| Self {
            morph: of.morph,
            seam: of.seam,
            ..sound
        };
        [place(first, second), place(second, first)]
"""),
("""                morph,
                origin: Some(seg),
                source: u16::try_from(out.len()).ok(),
            });
        }
    }
    out
}""","""                morph,
                seam: false,
                origin: Some(seg),
                source: u16::try_from(out.len()).ok(),
            });
        }
    }
    note_seams(&mut out);
    out
}

/// Marks the like consonants that meet in a word no law has been at yet.
fn note_seams(units: &mut [Unit]) {
    for i in 1..units.len() {
        units[i - 1].seam = is_like_consonant(units[i - 1].seg, units[i].seg);
    }
}

/// Makes one sound of like consonants that a change has brought together
/// within a morpheme, where there is no telling two from one (Hayes 1986,
/// "Inalterability in CV phonology"): a long one between vowels, and a short
/// one elsewhere.
fn fuse(units: &mut Vec<Unit>, frame: Frame<'_>) {
    let mut i = 0;
    while i + 1 < units.len() {
        let (a, b) = (units[i], units[i + 1]);
        if a.seam || a.morph != b.morph || !is_like_consonant(a.seg, b.seg) {
            i += 1;
            continue;
        }
        // What an open edge hides may be a vowel.
        let before = i.checked_sub(1).map_or(frame.left == Edge::Open, |j| {
            units[j].seg.is_vowel()
        });
        let after = units
            .get(i + 2)
            .map_or(frame.right == Edge::Open, |u| u.seg.is_vowel());
        let long = a.seg.consonant_of_length(before && after);
        units[i].seg = long.or(a.seg.consonant_of_length(false)).unwrap_or(a.seg);
        units[i].seam = b.seam;
        units.remove(i + 1);
    }
}"""),
("""    segs.iter()
        .enumerate()
        .map(|(i, &seg)| Unit {
            seg,
            stressed: false,
            secondary: false,
            tone: None,
            morph,
            origin: Some(seg),
            source: u16::try_from(i).ok(),
        })
        .collect()
}""","""    let unit = |(i, &seg): (usize, &Segment)| Unit {
        seg,
        stressed: false,
        secondary: false,
        tone: None,
        morph,
        seam: false,
        origin: Some(seg),
        source: u16::try_from(i).ok(),
    };
    let mut out: Vec<Unit> = segs.iter().enumerate().map(unit).collect();
    note_seams(&mut out);
    out
}"""),
("""/// Applies a law's rules in order. With `protect`, a rule that would leave
/// a word with no vowel does not apply to it: a law never empties a word.
""","""/// Applies a law's rules in order. With `protect`, a rule that would leave
/// a word with no vowel does not apply to it: a law never empties a word.
/// Like consonants that a rule brings together in a morpheme are one sound
/// before the next rule applies.
"""),
("""        if let Some(next) = rule.applied(current, frame)
            && (!protect || has_vowel(&next) || !has_vowel(current))
        {
            changed""","""        if let Some(mut next) = rule.applied(current, frame)
            && (!protect || has_vowel(&next) || !has_vowel(current))
        {
            fuse(&mut next, frame);
            changed"""),
("""                morph: near.morph,
                origin: None,""","""                morph: near.morph,
                seam: false,
                origin: None,"""),
("""    #[test]
    fn a_law_never_empties_a_word() {""","""    #[test]
    fn like_consonants_that_meet_are_one() {
        let show = |rule: &str, w: &str| {
            let rule: Rule = rule.parse().expect("parses");
            let after = apply_law(&[rule], &units_of(&word(w), 0), WORD_EDGES, true);
            crate::phonology::ipa::render_segments(&segments(&after))
        };
        assert_eq!(show("ə > Ø", "ka.tə.ta"), "katːa");
        assert_eq!(show("ə > Ø", "ka.tə.tra"), "katra");
        assert_eq!(show("a > Ø / _ #", "ka.tə.ta"), "katət");
        assert_eq!(show("ə > Ø", "ka.təta.tə"), "katːat");
        assert_eq!(show("ŋ > n", "aŋ.na"), "anːa");
        assert_eq!(show("a > Ø / t _", "a.ta.tːa"), "atːa");
        // Those that met when the word was made are still two.
        assert_eq!(show("ə > Ø", "kat.ta.kə.ka"), "kattakːa");
        // Nor are those of two morphemes one.
        let mut units = units_of(&word("ka.tə"), 0);
        units.extend(units_of(&word("ta"), 1));
        let rule: Rule = "ə > Ø".parse().expect("parses");
        let after = apply_law(&[rule], &units, WORD_EDGES, true);
        assert_eq!(
            crate::phonology::ipa::render_segments(&segments(&after)),
            "katta"
        );
    }

    #[test]
    fn a_law_never_empties_a_word() {"""),
])
sub('engine/src/history/mod.rs',[
("""            morph: 0,
            origin: None,""","""            morph: 0,
            seam: false,
            origin: None,"""),
])
sub('engine/src/lexicon/forms.rs',[
("""            segs.extend(onset);
            if let Some(v)""","""            // Within a root like consonants in a row would be one long one,
            // which is a sound of its own.
            let alike = segs.last().zip(onset.first());
            if alike.is_some_and(|(a, b)| is_like_consonant(*a, *b)) {
                segs.pop();
            }
            segs.extend(onset);
            if let Some(v)"""),
("segment::{Segment, is_geminate}","segment::{Segment, is_geminate, is_like_consonant}"),
])
sub('engine/src/history/sporadic.rs',[
("""                    let clean = has_hard_cluster(units) || !has_hard_cluster(&new);
""","""                    let clean = has_hard_cluster(units) || !has_hard_cluster(&new);
                    let clean = clean && like_pairs(&new) <= like_pairs(units);
"""),
("""fn is_liquid(""","""/// How often a word has the same consonant twice in a row.
fn like_pairs(units: &[Unit]) -> usize {
    let alike = |w: &&[Unit]| is_like_consonant(w[0].seg, w[1].seg);
    units.windows(2).filter(alike).count()
}

fn is_liquid("""),
("use crate::phonology::segment::Segment;","use crate::phonology::segment::{Segment, is_like_consonant};"),
])
sub('engine/src/history/loans.rs',[
("""    let own: Vec<Segment> = maker.inventory.all().collect();
    let vowel""","""    let own: Vec<Segment> = maker.inventory.all().collect();
    // Whether the lender has one long consonant or two short ones is all the
    // same to a foreign ear.
    let mut heard: Vec<StageUnit> = Vec::new();
    for u in units {
        match heard.last_mut() {
            Some(last) if is_like_consonant(last.seg, u.seg) => {
                last.seg = last.seg.consonant_of_length(true).unwrap_or(last.seg);
            }
            _ => heard.push(*u),
        }
    }
    let units = heard;
    let vowel"""),
("""    let segs: Vec<Segment> = units
        .iter()""","""    let mut segs: Vec<Segment> = units
        .iter()"""),
("""    maker.finish(&maker.harmonized(segs), &tones, None)
""","""    segs.dedup_by(|b, a| is_like_consonant(*a, *b));
    maker.finish(&maker.harmonized(segs), &tones, None)
"""),
("segment::{Segment, distance, is_geminate}","segment::{Segment, distance, is_geminate, is_like_consonant}"),
])
