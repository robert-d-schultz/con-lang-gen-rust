//! Counting over many families, for the example programs. Each family is
//! counted by itself, on whatever thread it was made, and the counts are
//! added up afterwards.

use std::collections::BTreeMap;
use std::ops::AddAssign;

/// How often each value came out under each heading.
#[derive(Default)]
pub struct Tally(pub BTreeMap<String, BTreeMap<String, u64>>);

impl Tally {
    /// Counts one more case of a value under a heading at each call.
    pub fn adder(&mut self) -> impl FnMut(&str, String) {
        |heading, value| {
            let values = self.0.entry(heading.to_owned()).or_default();
            *values.entry(value).or_default() += 1;
        }
    }
}

impl AddAssign for Tally {
    fn add_assign(&mut self, other: Self) {
        for (heading, values) in other.0 {
            let all = self.0.entry(heading).or_default();
            for (value, n) in values {
                *all.entry(value).or_default() += n;
            }
        }
    }
}
