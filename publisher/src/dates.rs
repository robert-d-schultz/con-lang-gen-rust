//! Dates as they are printed. The record counts years before the present;
//! a reader gets years of the Common Era.
//!
//! The present of the record is taken as the year 2000, though the book is of
//! the 2020s: nearly all its dates are rounded to a century, and that way they
//! stay round.

/// The year that a date before the present is counted back from.
const PRESENT: u32 = 2000;

/// The number of a year and its era. There is no year 0.
fn parts(bp: u32) -> (u32, &'static str) {
    match PRESENT.checked_sub(bp) {
        Some(0) => (1, "CE"),
        Some(year) => (year, "CE"),
        None => (bp - PRESENT, "BCE"),
    }
}

/// A date as a year: "2300 BCE", "1100 CE", or "the present".
#[must_use]
pub fn year(bp: u32) -> String {
    if bp == 0 {
        return "the present".to_owned();
    }
    let (year, era) = parts(bp);
    format!("{year} {era}")
}

/// Two dates with something between them, the era given once if it is one.
fn joined(from: u32, to: u32, by: &str) -> String {
    let (first, era) = parts(from);
    if to > 0 && era == parts(to).1 {
        format!("{first}{by}{}", year(to))
    } else {
        format!("{first} {era}{by}{}", year(to))
    }
}

/// A stretch of time as in a table: "2300–1800 BCE", "300 BCE–200 CE",
/// "1500 CE–present".
#[must_use]
pub fn span(from: u32, to: u32) -> String {
    if to == 0 {
        return format!("{}–present", year(from));
    }
    joined(from, to, "–")
}

/// The same after "between": "2300 and 1800 BCE", "300 BCE and 200 CE".
#[must_use]
pub fn and_year(from: u32, to: u32) -> String {
    joined(from, to, " and ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years_count_from_the_common_era() {
        assert_eq!(year(4300), "2300 BCE");
        assert_eq!(year(2001), "1 BCE");
        assert_eq!(year(2000), "1 CE");
        assert_eq!(year(900), "1100 CE");
        assert_eq!(year(0), "the present");
    }

    #[test]
    fn a_span_names_its_era_once() {
        assert_eq!(span(4300, 3800), "2300–1800 BCE");
        assert_eq!(span(2300, 1800), "300 BCE–200 CE");
        assert_eq!(span(2000, 1500), "1–500 CE");
        assert_eq!(span(500, 0), "1500 CE–present");
        assert_eq!(and_year(1000, 500), "1000 and 1500 CE");
        assert_eq!(and_year(2500, 1500), "500 BCE and 500 CE");
        assert_eq!(and_year(500, 0), "1500 CE and the present");
    }
}
