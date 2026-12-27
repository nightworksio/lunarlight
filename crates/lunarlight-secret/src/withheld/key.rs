//! What tells a key from a name where it stands in a path, by its letters alone.
//!
//! A key is drawn at random, and a name is written by somebody: a title, a slug, a date
//! and a version are made of words and numbers, parted by what parts words. So a text is
//! read piece by piece, and what is a word or a number says nothing of a key.

use super::names::segment_words;

/// The shortest run that reads as a key where it stands as a path segment of its own.
///
/// Longer than any word or version a path is built from, and shorter than the keys
/// and passkeys services put there: thirty-two hexadecimal digits is the usual shape.
pub(crate) const KEY_LENGTH: usize = 20;

/// The most characters of a piece that says nothing of what it stands in: `Q4`, `v2`
/// and `3D` are in titles, and a key is cut as short. The words of a name are as long
/// on the average at the least.
pub(crate) const SHORT: usize = 3;

/// The most digits of a number that ends words written together, `getUserById2`.
pub(crate) const MOST_NUMBER: usize = 4;

/// The length of a commit's hash.
pub(crate) const COMMIT: usize = 40;

/// What parts the pieces of a name or of a key.
pub(crate) const JOINTS: &str = "_:.=+-";

/// The kinds of characters a text holds.
#[derive(Clone, Copy, Default)]
struct Kinds {
    digit: bool,
    capital: bool,
    small: bool,
}

impl Kinds {
    /// The kinds `text`, of ASCII letters and digits, holds.
    fn of(text: &str) -> Self {
        Self {
            digit: text.bytes().any(|byte| byte.is_ascii_digit()),
            capital: text.bytes().any(|byte| byte.is_ascii_uppercase()),
            small: text.bytes().any(|byte| byte.is_ascii_lowercase()),
        }
    }

    /// The kinds of either.
    fn and(self, other: Self) -> Self {
        Self {
            digit: self.digit || other.digit,
            capital: self.capital || other.capital,
            small: self.small || other.small,
        }
    }
}

/// Whether `character` parts the pieces of a name or of a key.
fn joins(character: char) -> bool {
    JOINTS.contains(character)
}

/// Whether `text` reads as a key rather than as a name: long, of ASCII letters and
/// digits with `-`, `_`, `:`, `.`, `=` and `+` between them, and holding
///
/// - a run that is long on its own, and mixes letters with digits or capitals with
///   small letters, or
/// - a capital, a small letter and a digit, in what is no word.
///
/// A commit's hash is a name, and so is a digest after the name of its hash,
/// `sha256:…`.
pub(super) fn reads_as_key(text: &str) -> bool {
    let written = text
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || joins(character));
    if text.len() < KEY_LENGTH || !written {
        return false;
    }
    let mut kinds = Kinds::default();
    let (mut worded, mut keyed) = (false, false);
    let mut before = "";
    for piece in text.split(joins) {
        let digest = names_a_hash(before) && is_hexadecimal(piece);
        before = piece;
        if digest || piece.len() == COMMIT && is_hexadecimal(piece) {
            continue;
        }
        let long = piece.len() > SHORT;
        if is_words(piece) {
            worded |= long;
            continue;
        }
        if piece.len() >= KEY_LENGTH {
            return true;
        }
        keyed |= long;
        kinds = kinds.and(Kinds::of(piece));
    }
    kinds.digit && kinds.capital && kinds.small && (keyed || !worded)
}

/// Whether `piece` is the name of a hash, after which its digest stands.
fn names_a_hash(piece: &str) -> bool {
    let name = piece.to_ascii_lowercase();
    name == "md5"
        || name
            .strip_prefix("sha")
            .is_some_and(|bits| !bits.is_empty() && bits.bytes().all(|bit| bit.is_ascii_digit()))
}

/// Whether `piece` is written as a digest is, in small hexadecimal digits.
fn is_hexadecimal(piece: &str) -> bool {
    piece
        .bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `piece` is a number, a word in one case or with a capital first, or words
/// written together, `getUserById2`: those are three letters long on the average at the
/// least, and what is drawn at random changes case sooner.
fn is_words(piece: &str) -> bool {
    let letters = piece.trim_end_matches(|character: char| character.is_ascii_digit());
    let digits = piece.len().saturating_sub(letters.len());
    if letters.is_empty() {
        return true;
    }
    let kinds = Kinds::of(letters);
    if kinds.digit {
        return false;
    }
    let words = segment_words(letters).len();
    let joined = kinds.capital && kinds.small && letters.len() >= SHORT.saturating_mul(words);
    joined && digits <= MOST_NUMBER || digits == 0 && words == 1
}
