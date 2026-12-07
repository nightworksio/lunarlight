//! An attribute list split into its pairs, as RFC 8216 §4.2 writes one.
//!
//! A list is split at the commas outside quoted strings, so a quoted value
//! holding a comma, or holding the letters `URI="`, is one value of one
//! attribute. Nothing else in the grammar is loosened: a name is capitals,
//! digits and `-`, no space stands anywhere, and the pairs are parted by
//! single commas with none after the last. Two readers that loosen it
//! differently read one playlist differently, and one of them is the
//! player.

use std::ops::Range;

/// One pair of a list, as places in the text the list was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pair {
    /// The name.
    pub(crate) name: Range<usize>,
    /// The value, with its quotes where it is quoted.
    pub(crate) value: Range<usize>,
    /// Whether the value is quoted.
    pub(crate) quoted: bool,
}

/// The pairs of the list `text`, whose first byte is byte `offset` of the
/// text it is in; or, where it is not a list, the byte where it stops being
/// one.
pub(crate) fn split(text: &str, offset: usize) -> Result<Vec<Pair>, usize> {
    let bytes = text.as_bytes();
    let at = |place: usize| offset.saturating_add(place);
    let mut pairs = Vec::new();
    let mut place = 0;
    loop {
        let start = place;
        while bytes
            .get(place)
            .is_some_and(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'-')
        {
            place = place.saturating_add(1);
        }
        if place == start || bytes.get(place) != Some(&b'=') {
            return Err(at(place));
        }
        let name = at(start)..at(place);
        place = place.saturating_add(1);
        let opened = place;
        let quoted = bytes.get(place) == Some(&b'"');
        if quoted {
            let inside = place.saturating_add(1);
            let close = bytes
                .get(inside..)
                .and_then(|rest| rest.iter().position(|byte| *byte == b'"'))
                .ok_or(at(place))?;
            place = inside.saturating_add(close).saturating_add(1);
        } else {
            while let Some(byte) = bytes.get(place).filter(|byte| **byte != b',') {
                if matches!(byte, b'"' | b' ' | b'\t') {
                    return Err(at(place));
                }
                place = place.saturating_add(1);
            }
            if place == opened {
                return Err(at(place));
            }
        }
        pairs.push(Pair {
            name,
            value: at(opened)..at(place),
            quoted,
        });
        match bytes.get(place) {
            None => return Ok(pairs),
            Some(b',') if place.saturating_add(1) < bytes.len() => {
                place = place.saturating_add(1);
            }
            Some(_) => return Err(at(place)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Vec<(&str, &str, bool)>, usize> {
        split(text, 0).map(|pairs| {
            pairs
                .into_iter()
                .map(|pair| (&text[pair.name], &text[pair.value], pair.quoted))
                .collect()
        })
    }

    #[test]
    fn a_list_is_split_at_the_commas_outside_quotes() {
        assert_eq!(
            read("BANDWIDTH=1,CODECS=\"avc1.64001f,mp4a.40.2\",RESOLUTION=416x234"),
            Ok(vec![
                ("BANDWIDTH", "1", false),
                ("CODECS", "\"avc1.64001f,mp4a.40.2\"", true),
                ("RESOLUTION", "416x234", false),
            ])
        );
        assert_eq!(
            read("NAME=\"x,URI=seg.ts\",URI=\"a.m3u8\""),
            Ok(vec![
                ("NAME", "\"x,URI=seg.ts\"", true),
                ("URI", "\"a.m3u8\"", true),
            ])
        );
        assert_eq!(read("A-1=\"\""), Ok(vec![("A-1", "\"\"", true)]));
    }

    #[test]
    fn anything_the_grammar_has_no_place_for_is_refused_where_it_stands() {
        let refused = [
            ("", 0),
            ("=1", 0),
            ("uri=\"x\"", 0),
            ("A", 1),
            ("A =1", 1),
            ("A= 1", 2),
            ("A=", 2),
            ("A=1,", 3),
            ("A=1,,B=2", 4),
            ("A=\"x", 2),
            ("A=\"x\"B=1", 5),
            ("A=\"x\" ,B=1", 5),
            ("A=x\"", 3),
            ("A=x\ty", 3),
            ("\"URI=a\",URI=\"b\"", 0),
        ];
        for (text, at) in refused {
            assert_eq!(read(text), Err(at), "{text}");
        }
    }

    #[test]
    fn places_are_in_the_text_the_list_is_in() {
        let pairs = split("A=\"b\"", 10).unwrap();
        assert_eq!(
            pairs,
            vec![Pair {
                name: 10..11,
                value: 12..15,
                quoted: true
            }]
        );
        assert_eq!(split("A=", 10), Err(12));
    }
}
