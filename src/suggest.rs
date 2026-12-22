//! Finding the name someone probably meant, for "Did you mean ...?"

/// The number of insertions, deletions, substitutions and swaps of two
/// neighbouring characters needed to turn `a` into `b`. A swap counts as one
/// edit because swapped letters are the most common typo.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut before_previous = Vec::new();
    let mut previous: Vec<usize> = (0..=b.len()).collect();

    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (row[j - 1] + 1)
                .min(previous[j] + 1)
                .min(previous[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                let swapped: &Vec<usize> = &before_previous;
                best = best.min(swapped[j - 2] + 1);
            }
            row.push(best);
        }
        before_previous = std::mem::replace(&mut previous, row);
    }
    previous[b.len()]
}

/// The candidate most similar to `text`, or `None` if none is similar enough
/// to be a likely typo. Ties go to the alphabetically first.
pub fn closest<'a>(text: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let length = text.chars().count();
    let limit = (length / 3).clamp(1, 3);
    candidates
        .into_iter()
        .filter(|candidate| *candidate != text)
        .map(|candidate| (distance(text, candidate), candidate))
        .filter(|(distance, _)| *distance <= limit && *distance < length)
        .min()
        .map(|(_, candidate)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_likely_typo() {
        assert_eq!(
            closest("save_fiel", ["save_file", "quit"]),
            Some("save_file")
        );
        assert_eq!(closest("layuot", ["sidebar", "layout"]), Some("layout"));
        assert_eq!(
            closest("afte", ["after", "swapped", "object"]),
            Some("after")
        );
    }

    #[test]
    fn picks_the_nearest_candidate() {
        assert_eq!(
            closest("titel", ["tile", "title", "subtitle"]),
            Some("title")
        );
    }

    #[test]
    fn suggests_nothing_when_nothing_is_close() {
        assert_eq!(closest("zzz", ["save_file", "quit"]), None);
        assert_eq!(closest("x", ["y"]), None);
        assert_eq!(closest("anything", []), None);
    }

    #[test]
    fn never_suggests_the_same_name() {
        assert_eq!(closest("save_file", ["save_file"]), None);
    }
}
