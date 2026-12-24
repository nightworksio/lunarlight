//! Every text of a few pieces, for a test that tries all of a small space.

/// Every text made of up to `longest` of `pieces`, each joined as it is:
/// the empty text first, then the texts of one piece, then those of two,
/// and so on. Texts of one length stand in the order of their pieces, the
/// first piece of a text counting most, as numbers written in the pieces
/// as digits do.
///
/// A test that draws its inputs tries some of them. One whose inputs are
/// short texts of a few pieces that matter to it, a wildcard, a separator
/// and a letter, tries all of them, and holds each to a plain definition
/// of what is tested.
///
/// With `n` pieces there are `1 + n + n² + … + n^longest` texts, so it is
/// for a small space alone: ten pieces up to five long are 111,111 texts,
/// and one piece or one length more is ten times that. A piece that is
/// given twice is joined twice, and no text is left out for being the
/// same as another. With no pieces, the empty text is the only one.
///
/// ```
/// use lunarlight_testkit::every_text;
///
/// assert_eq!(
///     every_text(&["a", "/"], 2),
///     ["", "a", "/", "aa", "a/", "/a", "//"]
/// );
/// ```
#[must_use]
pub fn every_text(pieces: &[&str], longest: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    // Where the longest texts made so far begin: the next ones are each of
    // them with one piece more.
    let mut from = 0;
    for _ in 0..longest {
        let longer: Vec<String> = all
            .iter()
            .skip(from)
            .flat_map(|text| {
                pieces
                    .iter()
                    .map(move |&piece| [text.as_str(), piece].concat())
            })
            .collect();
        from = all.len();
        all.extend(longer);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortest_come_first_and_each_length_in_the_order_of_its_pieces() {
        assert_eq!(
            every_text(&["a", "b"], 3),
            [
                "", "a", "b", "aa", "ab", "ba", "bb", "aaa", "aab", "aba", "abb", "baa", "bab",
                "bba", "bbb"
            ]
        );
        assert_eq!(
            every_text(&["{x}", "/", ""], 2),
            [
                "", "{x}", "/", "", "{x}{x}", "{x}/", "{x}", "/{x}", "//", "/", "{x}", "/", ""
            ],
            "a piece is joined whole, and an empty one is a piece as any other"
        );
    }

    #[test]
    fn there_is_one_text_for_each_way_to_pick_the_pieces() {
        for (pieces, longest, texts) in [
            (&["a", "b", "c"][..], 0, 1),
            (&["a", "b", "c"], 1, 4),
            (&["a", "b", "c"], 2, 13),
            (&["a", "b", "c"], 4, 121),
            (&["a"], 5, 6),
            (&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"], 3, 1111),
        ] {
            let all = every_text(pieces, longest);
            assert_eq!(all.len(), texts, "{pieces:?} {longest}");
            let longest_made = all.iter().map(String::len).max();
            assert_eq!(longest_made, Some(longest), "{pieces:?} {longest}");
            let mut distinct = all.clone();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), texts, "{pieces:?} {longest}");
        }
    }

    #[test]
    fn nothing_longer_than_asked_and_nothing_of_no_pieces() {
        assert_eq!(every_text(&["a", "b"], 0), [""]);
        assert_eq!(every_text(&[], 0), [""]);
        assert_eq!(every_text(&[], 3), [""]);
        assert_eq!(every_text(&["a"], 1), ["", "a"]);
    }

    #[test]
    fn a_piece_given_twice_is_joined_twice() {
        assert_eq!(
            every_text(&["a", "a"], 2),
            ["", "a", "a", "aa", "aa", "aa", "aa"]
        );
    }
}
