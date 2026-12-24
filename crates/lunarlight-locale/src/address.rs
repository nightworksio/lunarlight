//! The words a language addresses its reader with, formally and informally,
//! and where a text has them, from `data/address.txt` and `data/word.txt`.
//!
//! Many languages have two ways to say `you`: German `Sie` and `du`, French
//! `vous` and `tu`. The words that tell them apart are a closed class of each
//! grammar, its pronouns of address and their possessives, and
//! `data/README.md` says what each language's are taken from. A verb's
//! ending tells it too, and is not looked at: that takes a grammar, and this
//! is a list.
//!
//! Nothing is taken apart before it is asked for: a language's words are
//! read from their lines each time a text is looked through, and whether a
//! character is of a word is found by halving the ranges of `word.txt`.

use std::ops::Range;

use crate::Tag;
use crate::cldr::{find, likely, line};

/// The words of each language, and where a sentence starts.
const ADDRESS: &str = include_str!("../data/address.txt");

/// Which characters make a word, and the small letter of a capital.
const WORD: &str = include_str!("../data/word.txt");

/// Each language that addresses every reader one way.
const ONE_WAY: &str = line(ADDRESS, "one-way");

/// The characters after which a sentence starts, besides a line feed.
const ENDS: &str = line(ADDRESS, "ends");

/// `capital=small` for each capital of a letter that a word found in any
/// case has, sorted by the capitals' bytes.
const LOWER: &str = line(WORD, "lower");

/// The characters of a word, as ranges in order: `first-last`, each six
/// hexadecimal digits, with a space between two ranges.
const RANGES: &str = line(WORD, "word");

/// How many digits a character is written in.
const DIGITS: usize = 6;

/// Where the last character of a range is written in it, after the first
/// and a `-`.
const LAST: usize = DIGITS + 1;

/// How many bytes a range takes, with the space after it.
const RANGE: usize = LAST + DIGITS + 1;

/// The steps a range is found in, each half the one before: together they
/// reach 4095 ranges, which a test holds [`RANGES`] to.
const STEPS: [usize; 12] = [2048, 1024, 512, 256, 128, 64, 32, 16, 8, 4, 2, 1];

/// Which way a word addresses its reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Address {
    /// With distance, as German `Sie` and French `vous` do.
    Formal,
    /// As a friend, as German `du` and French `tu` do.
    Informal,
}

impl Address {
    /// Its name, as the vectors write it: `formal` or `informal`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Formal => "formal",
            Self::Informal => "informal",
        }
    }
}

/// A word that addresses a reader one way, and how it is found in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AddressWord {
    text: &'static str,
    address: Address,
    exact: bool,
    ambiguous: bool,
    starting: bool,
}

impl AddressWord {
    /// The word as `written` in a line of the data: its text, and after a
    /// `/` the letters that mark it.
    fn read(address: Address, written: &'static str) -> Self {
        let (text, marks) = written.split_once('/').unwrap_or((written, ""));
        Self {
            text,
            address,
            exact: marks.contains('x'),
            ambiguous: marks.contains('a'),
            starting: marks.contains('s'),
        }
    }

    /// The word, as the data holds it: composed (NFC), and in small letters
    /// unless it [is exact](Self::is_exact).
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        self.text
    }

    /// Which way it addresses the reader.
    #[must_use]
    pub fn address(&self) -> Address {
        self.address
    }

    /// Whether it is found only as it is written, capitals and all. German
    /// `Sie` is: `sie` is "she" and "they". Any other word is found in any
    /// case.
    #[must_use]
    pub fn is_exact(&self) -> bool {
        self.exact
    }

    /// Whether the word also means something that addresses nobody this
    /// way, wherever it stands: French `vous` speaks to several readers as
    /// well as politely to one, and Spanish `su` is also "his" and "their".
    #[must_use]
    pub fn is_ambiguous(&self) -> bool {
        self.ambiguous
    }

    /// Whether the word is ambiguous where a sentence starts, and only
    /// there: its capital is what tells it apart, and the first word of a
    /// sentence has one whatever it is, so `Sie kommen` may be "they come".
    #[must_use]
    pub fn is_ambiguous_at_start(&self) -> bool {
        self.starting
    }

    /// How many bytes the word takes at the start of `rest`, where `rest`
    /// starts with it and it ends where a word of the text does.
    ///
    /// A character of the text is the word's where it is the same, or, for
    /// a word found in any case, where its small letter is.
    fn length(&self, rest: &str) -> Option<usize> {
        let mut left = rest.chars();
        for wanted in self.text.chars() {
            let found = left.next()?;
            if found != wanted && (self.exact || lower(found) != Some(wanted)) {
                return None;
            }
        }
        let length = rest.len().saturating_sub(left.as_str().len());
        // A word that ends in a character of a word, as all but French `t'`
        // do, is whole where no such character follows it: `du` is not the
        // start of `durch`. A word of no characters ends in nothing, and is
        // found nowhere.
        let open = self.text.chars().next_back().is_none_or(is_word);
        (!open || !left.next().is_some_and(is_word)).then_some(length)
    }
}

/// A word of a text that addresses its reader, and where it is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AddressMark {
    word: AddressWord,
    range: Range<usize>,
    ambiguous: bool,
}

impl AddressMark {
    /// The word that was found, as the data holds it, which is not always
    /// how the text writes it: `du` for `Du`.
    #[must_use]
    pub fn word(&self) -> AddressWord {
        self.word
    }

    /// Which way the word addresses the reader.
    #[must_use]
    pub fn address(&self) -> Address {
        self.word.address
    }

    /// Where the word is in the text, in bytes of its UTF-8, which are
    /// boundaries of characters.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// Whether this may be something else than a reader addressed this way:
    /// the word [is ambiguous](AddressWord::is_ambiguous), or it is
    /// [ambiguous where a sentence starts](AddressWord::is_ambiguous_at_start)
    /// and one starts here.
    #[must_use]
    pub fn is_ambiguous(&self) -> bool {
        self.ambiguous
    }
}

/// The words a language addresses its reader with, formally and informally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AddressWords {
    /// The lines of the data the words are in: the formal words of the
    /// language and of its region, and the informal ones likewise.
    lines: [(Address, &'static str); 4],
}

impl AddressWords {
    /// Every word, the formal ones first, and a region's after its
    /// language's.
    pub fn words(&self) -> impl Iterator<Item = AddressWord> + use<> {
        self.lines.into_iter().flat_map(|(address, line)| {
            line.split_ascii_whitespace()
                .map(move |written| AddressWord::read(address, written))
        })
    }

    /// Each word of `text` that addresses its reader, in the order of the
    /// text. No two overlap, and nothing is said of what they add up to:
    /// which marks count, and what a text with both kinds is, is the
    /// caller's to decide.
    ///
    /// A word is found whole. A character is of a word where Unicode calls
    /// it a letter, a mark, a number or a connector such as `_`, or where it
    /// formats a text without being seen, as a soft hyphen does; a zero
    /// width space is none. So `du` is not found in `durch`, and is found in
    /// `Hast du's` and in `kannst-du`, since an apostrophe and a hyphen are
    /// of no word.
    ///
    /// A word is found in any case unless it [is
    /// exact](AddressWord::is_exact). A sentence starts at the start of the
    /// text, and after `.`, `!`, `?`, `…`, `:` or a line feed, until the next
    /// word: an abbreviation's full stop starts one too, which makes a mark
    /// ambiguous and never sure.
    ///
    /// The text is not normalized, and the words are composed (NFC), so a
    /// decomposed `tú` is not found. It is not found as `tu` either: its
    /// accent is a mark, and so of the word. A caller with decomposed text
    /// composes it first, and one whose text has placeholders takes them
    /// out, since `{du}` is a word here.
    ///
    /// The text is read once. Each word of it is held to each word of the
    /// language, of which there are fewer than a hundred, so the time is the
    /// text's length times what the data bounds, and the only memory is the
    /// marks.
    ///
    /// ```
    /// use lunarlight_locale::{Address, Tag};
    ///
    /// let german = "de".parse::<Tag>()?.addressing().words().expect("German has both");
    /// let marks = german.marks("Haben Sie dein Konto?");
    /// assert_eq!(marks[0].range(), 6..9);
    /// assert_eq!(marks[0].address(), Address::Formal);
    /// assert_eq!(marks[1].word().as_str(), "dein");
    /// // Where a sentence starts, `Sie` may be "they".
    /// assert!(german.marks("Sie kommen.")[0].is_ambiguous());
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    #[must_use]
    pub fn marks(&self, text: &str) -> Vec<AddressMark> {
        let mut marks = Vec::new();
        // Whether the character before is of a word, and whether a sentence
        // starts: nothing of a word has been read since its start.
        let (mut inside, mut starting) = (false, true);
        for (at, character) in text.char_indices() {
            let of_word = is_word(character);
            if of_word && !inside {
                let rest = text.get(at..).unwrap_or_default();
                // No text is found as two of a language's words, which the
                // generator of the data holds, so the first is the only one.
                let found = self
                    .words()
                    .find_map(|word| Some((word, word.length(rest)?)));
                if let Some((word, length)) = found {
                    marks.push(AddressMark {
                        word,
                        range: at..at.saturating_add(length),
                        ambiguous: word.ambiguous || (word.starting && starting),
                    });
                }
            }
            starting = !of_word && (starting || character == '\n' || ENDS.contains(character));
            inside = of_word;
        }
        marks
    }
}

/// What is known of how a language addresses its reader.
///
/// A language the data says nothing of is [`Unknown`](Self::Unknown), which
/// is not [`OneWay`](Self::OneWay): Swedish has `du` and `ni`, and no list
/// here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Addressing {
    /// The language tells a formal address from an informal one, and these
    /// are the words it does so with.
    Words(AddressWords),
    /// The language addresses every reader one way, as English does with
    /// `you`.
    OneWay,
    /// No list is held for the language, which says nothing of the
    /// language.
    Unknown,
}

impl Addressing {
    /// Its name, as the vectors write it: `words`, `one_way` or `unknown`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Words(_) => "words",
            Self::OneWay => "one_way",
            Self::Unknown => "unknown",
        }
    }

    /// The words, where the language has them.
    #[must_use]
    pub fn words(self) -> Option<AddressWords> {
        match self {
            Self::Words(words) => Some(words),
            Self::OneWay | Self::Unknown => None,
        }
    }
}

impl Tag {
    /// What is known of how the language addresses its reader: the words
    /// that do so formally and informally, that it has one way only, or
    /// nothing.
    ///
    /// The tag is first made [`canonical`](Tag::canonical), so `mo` is
    /// answered as `ro` is. The words are its language's, and where the
    /// data has words for its region, those as well: in Portugal `você`
    /// keeps a reader at a distance, and in Brazil it is how everyone is
    /// addressed and tells nothing, so `pt-PT` has it and `pt` and `pt-BR`
    /// do not. A tag without a region is not given the likely one.
    ///
    /// The words are in the script the language is likely written in, so a
    /// tag that names another script, as `ru-Latn`, is unknown. Variants and
    /// extensions change nothing.
    ///
    /// ```
    /// use lunarlight_locale::{Addressing, Tag};
    ///
    /// assert_eq!("en-GB".parse::<Tag>()?.addressing(), Addressing::OneWay);
    /// assert_eq!("sv".parse::<Tag>()?.addressing(), Addressing::Unknown);
    /// let dutch = "nl-BE".parse::<Tag>()?.addressing().words().expect("Dutch has both");
    /// assert!(dutch.words().any(|word| word.as_str() == "jij"));
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    #[must_use]
    pub fn addressing(&self) -> Addressing {
        let tag = self.canonical();
        let Some(language) = tag.language() else {
            return Addressing::Unknown;
        };
        if ONE_WAY.split(' ').any(|one_way| one_way == language) {
            return Addressing::OneWay;
        }
        let region = tag.region().unwrap_or_default();
        let held = |kind: &str, key: &str| line(ADDRESS, &format!("{kind}-{key}"));
        // No line is of a language and nothing after its hyphen, so a tag
        // without a region has no words of one.
        let lines = [
            (Address::Formal, held("formal", language)),
            (
                Address::Formal,
                held("formal", &format!("{language}-{region}")),
            ),
            (Address::Informal, held("informal", language)),
            (
                Address::Informal,
                held("informal", &format!("{language}-{region}")),
            ),
        ];
        let written = |script: &str| likely(language).is_some_and(|found| found.script == script);
        let listed = lines.iter().any(|(_, line)| !line.is_empty());
        if listed && tag.script().is_none_or(written) {
            Addressing::Words(AddressWords { lines })
        } else {
            Addressing::Unknown
        }
    }
}

/// The small letter of `character`, where it is a capital of a letter that
/// a word found in any case has.
fn lower(character: char) -> Option<char> {
    let mut buffer = [0; 4];
    find(LOWER, character.encode_utf8(&mut buffer))?
        .chars()
        .next()
}

/// Whether `character` is of a word: in one of the [`RANGES`].
///
/// The ranges are in order, so those that start at or before the character
/// are the first so many, and how many is found a step at a time, each half
/// the one before. The character is of a word where the last of them
/// reaches it.
fn is_word(character: char) -> bool {
    let code = u32::from(character);
    let starting = STEPS.iter().fold(0_usize, |starting, step| {
        let further = starting.saturating_add(*step);
        // A step is one range or more, so there is a range before `further`.
        match bound(further.saturating_sub(1), 0) {
            Some(first) if first <= code => further,
            _ => starting,
        }
    });
    starting
        .checked_sub(1)
        .and_then(|last| bound(last, LAST))
        .is_some_and(|last| code <= last)
}

/// The character written `at` so many bytes into the range of `index`, the
/// first being 0, or nothing past the last range.
fn bound(index: usize, at: usize) -> Option<u32> {
    let start = index.saturating_mul(RANGE).saturating_add(at);
    let digits = RANGES.get(start..start.saturating_add(DIGITS))?;
    u32::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
mod tests;
