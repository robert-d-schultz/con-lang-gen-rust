exec(open('../p1.py',encoding='utf8').read().split("sub('engine")[0])
sub('engine/src/history/evolve.rs',[
("""    /// Its start, in years before the present.
    date_bp: u32,
    /// Which lexemes""","""    /// Its start, in years before the present.
    date_bp: u32,
    /// Its length, and whether it is the last of the branch.
    years: u32,
    last: bool,
    /// Which lexemes"""),
("""/// Draws and applies the laws of one epoch.
""","""/// How many laws an epoch has, in proportion to its length: each of those a
/// whole one would have is let through with the chance that it falls within
/// the years there are. A branch that comes to its end with no law `yet` has
/// one all the same.
fn number_of_laws(t: &Timing, epoch: &Epoch<'_>, none_yet: bool, rng: &mut Stream) -> u32 {
    let whole = rng.range_inclusive(t.laws_per_epoch_min, t.laws_per_epoch_max);
    let share = Probability::ALWAYS.scaled(u64::from(epoch.years), u64::from(t.epoch_years));
    let n = (0..whole).map(|_| u32::from(rng.chance(share))).sum();
    if epoch.last && none_yet { n.max(1) } else { n }
}

/// Draws and applies the laws of one epoch.
"""),
("""        number,
        date_bp,
        alive,
        neighbours,
    } = epoch;""","""        number,
        date_bp,
        alive,
        neighbours,
        ..
    } = epoch;"""),
("""    let t = &d.timing;
    let base = &parent""","""    let base = &parent"""),
("""    let n = rng.range_inclusive(t.laws_per_epoch_min, t.laws_per_epoch_max);
    for _ in 0..n {""","""    let n = number_of_laws(&d.timing, &epoch, laws.log.is_empty(), rng);
    for _ in 0..n {"""),
("""    for epoch in 1..=branch.epochs(t.epoch_years) {
""","""    let epochs = branch.epochs(t.epoch_years);
    for epoch in 1..=epochs {
"""),
("""                date_bp,
                alive: &alive,
                neighbours""","""                date_bp,
                years: branch.epoch_length(epoch, t.epoch_years),
                last: epoch == epochs,
                alive: &alive,
                neighbours"""),
("use super::catalogue::{CatalogueLaw, Load, Pressure, SoundChangeData};","use super::catalogue::{CatalogueLaw, Load, Pressure, SoundChangeData, Timing};"),
("""    #[test]
    fn the_epochs_cover""","""    #[test]
    fn laws_come_in_proportion_to_the_years() {
        let timing = Timing {
            epoch_years: 500,
            laws_per_epoch_min: 1,
            laws_per_epoch_max: 3,
        };
        let mut rng = Stream::new(Seed(1), "laws");
        let mut laws_in = |years, last, none_yet| -> u32 {
            let epoch = Epoch {
                number: 1,
                date_bp: 2000,
                years,
                last,
                alive: &[],
                neighbours: &[],
            };
            let one = |_| number_of_laws(&timing, &epoch, none_yet, &mut rng);
            (0..10_000).map(one).sum()
        };
        for (years, want) in [(500, 20_000), (300, 12_000), (100, 4_000)] {
            let n = laws_in(years, true, false);
            assert!(n.abs_diff(want) < 400, "{years} years: {n}");
        }
        // Each of these branches has one at least.
        assert!(laws_in(100, true, true) >= 10_000);
        assert!(laws_in(100, false, true) < 10_000);
    }

    #[test]
    fn the_epochs_cover"""),
])
sub('data/sound_changes.toml',[
("""# A branch is cut into epochs, and each epoch draws a few laws. The tree's
# dates are in family.toml.
""","""# A branch is cut into epochs, and each epoch draws a few laws. The last epoch
# is mostly shorter, and has fewer in proportion, but every branch has one at
# least. The tree's dates are in family.toml.
"""),
])
