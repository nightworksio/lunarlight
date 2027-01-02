//! A name held to an alphabet and a bound: the one check every component
//! makes of a name it keeps, so that each refuses one for the same reasons,
//! called by the same words, at the same place.

/// Why a name was refused, as [`held`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HeldKind {
    /// It is empty.
    Empty,
    /// It is longer than it may be.
    TooLong,
    /// It holds a byte it may not.
    Character,
}

impl HeldKind {
    /// Every kind, in the order [`held`] asks of a name.
    pub const ALL: [Self; 3] = [Self::Empty, Self::TooLong, Self::Character];

    /// The kind's name, in `snake_case`: `empty`, `too_long` or
    /// `character`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::Character => "character",
        }
    }
}

crate::named!(HeldKind);

/// Whether `text` is a name: not empty, no more than `most` bytes, and
/// each of its bytes one `takes` takes at its place, counted from 0.
///
/// A name is asked of in that order, so a text that is empty or too long
/// is refused as such whatever bytes it holds. Its bytes are asked of one
/// by one, never its characters, as a host takes a name by its bytes: a
/// character of several bytes is refused at the first one refused.
///
/// # Errors
///
/// Why it is not, and where: 0 for one that is empty, `most` for one too
/// long, and the place of the first byte `takes` refuses. The text itself
/// is never repeated, as it may have been meant as something else.
pub fn held(
    text: &str,
    most: usize,
    takes: impl Fn(usize, u8) -> bool,
) -> Result<(), (HeldKind, usize)> {
    if text.is_empty() {
        return Err((HeldKind::Empty, 0));
    }
    if text.len() > most {
        return Err((HeldKind::TooLong, most));
    }
    match text
        .bytes()
        .enumerate()
        .find(|&(at, byte)| !takes(at, byte))
    {
        Some((at, _)) => Err((HeldKind::Character, at)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lower-case ASCII letters and a hyphen, never first.
    fn lower(at: usize, byte: u8) -> bool {
        byte.is_ascii_lowercase() || (at > 0 && byte == b'-')
    }

    #[test]
    fn a_name_of_the_alphabet_and_up_to_the_bound_is_held() {
        assert_eq!(held("a", 4, lower), Ok(()));
        assert_eq!(held("ab-c", 4, lower), Ok(()));
    }

    #[test]
    fn an_empty_name_is_refused_at_0_whatever_the_alphabet() {
        assert_eq!(held("", 4, |_, _| true), Err((HeldKind::Empty, 0)));
        assert_eq!(held("", 0, lower), Err((HeldKind::Empty, 0)));
    }

    #[test]
    fn a_name_one_byte_past_the_bound_is_refused_at_the_bound() {
        assert_eq!(held("abcde", 4, lower), Err((HeldKind::TooLong, 4)));
        // Too long is said before a byte it may not hold.
        assert_eq!(held("ABCDE", 4, lower), Err((HeldKind::TooLong, 4)));
        // The bound is in bytes: two characters of two bytes each fill it.
        assert_eq!(held("éé", 4, |_, _| true), Ok(()));
        assert_eq!(held("ééa", 4, |_, _| true), Err((HeldKind::TooLong, 4)));
    }

    #[test]
    fn the_first_byte_refused_is_named_by_its_place() {
        assert_eq!(held("-a", 4, lower), Err((HeldKind::Character, 0)));
        assert_eq!(held("a-B", 4, lower), Err((HeldKind::Character, 2)));
        assert_eq!(held("aB_", 4, lower), Err((HeldKind::Character, 1)));
        // A character outside ASCII is refused at its first byte.
        assert_eq!(held("aé", 4, lower), Err((HeldKind::Character, 1)));
    }

    #[test]
    fn each_kind_is_named_in_snake_case_and_found_by_its_name() {
        assert_eq!(
            HeldKind::ALL.map(HeldKind::name),
            ["empty", "too_long", "character"]
        );
        for kind in HeldKind::ALL {
            assert_eq!(HeldKind::named(kind.name()), Some(kind));
        }
    }
}
