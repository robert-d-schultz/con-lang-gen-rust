//! How far apart two sequences are, whether of letters or of sounds.

/// The Levenshtein distance: how many insertions, losses and replacements
/// lead from `a` to `b`.
#[must_use]
pub fn edit_distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::edit_distance;
    use crate::phonology::word::Morph;

    #[test]
    fn letters_inserted_deleted_and_changed_count() {
        let far = |a: &str, b: &str| {
            let letters = |s: &str| s.chars().collect::<Vec<_>>();
            edit_distance(&letters(a), &letters(b))
        };
        assert_eq!(far("kitten", "sitting"), 3);
        assert_eq!(far("", "abc"), 3);
        assert_eq!(far("piémp", "piémp"), 0);
        assert_eq!(far("piémpun", "piémpyn"), 1);
    }

    #[test]
    fn sounds_count_as_wholes() {
        let sounds = |s: &str| s.parse::<Morph>().expect("sounds").0;
        assert_eq!(edit_distance(&sounds("kata"), &sounds("kata")), 0);
        assert_eq!(edit_distance(&sounds("kata"), &sounds("kat")), 1);
        assert_eq!(edit_distance(&sounds("kata"), &sounds("hada")), 2);
        assert_eq!(edit_distance(&[], &sounds("ta")), 2);
    }
}
