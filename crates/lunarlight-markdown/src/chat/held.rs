//! Whether a profile a caller gives writes a target's markup as safely as
//! the target's own profile does.
//!
//! A profile's marks, its bullet, its task marks and its rule are written
//! into a message as they are given, never escaped: they are markup, and
//! escaping them would show them as text. So a mark is where a caller
//! could write a mention, a link or a character that undoes the escape
//! after it, and a profile held to the target's own is held to marks that
//! can write none of those.

use lunarlight_said::Message;

use super::profile::{Fences, Heading, Profile};
use crate::messages;

/// What a profile does otherwise than the one it is held to, as
/// [`Profile::held_to`] finds it: the first of these, in the order they
/// are declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ProfileError {
    /// It escapes text otherwise.
    Escape,
    /// It writes links otherwise.
    Links,
    /// It shows a link's target as it is written where the other does
    /// not, or not where it does.
    TargetsAsWritten,
    /// It writes HTML beside the body where the other writes none, or
    /// none where it does.
    Html,
    /// It leaves whole a sigil the other breaks.
    Sigils,
    /// It keeps as a link a link the other keeps as its text, as a mention.
    Mentions,
    /// It fences code where the other fences none, so the code is not
    /// escaped as the other escapes it.
    Fences,
    /// The mark a heading is wrapped in is not one held.
    Heading,
    /// The emphasis mark is not one held.
    Emphasis,
    /// The strong mark is not one held.
    Strong,
    /// The strike mark is not one held.
    Strike,
    /// The bullet is not one held.
    Bullet,
    /// A task's mark, done or to do, is not one held.
    Tasks,
    /// The rule is not one held.
    Rule,
}

impl ProfileError {
    /// Every fault, in the order they are declared.
    pub const ALL: [Self; 14] = [
        Self::Escape,
        Self::Links,
        Self::TargetsAsWritten,
        Self::Html,
        Self::Sigils,
        Self::Mentions,
        Self::Fences,
        Self::Heading,
        Self::Emphasis,
        Self::Strong,
        Self::Strike,
        Self::Bullet,
        Self::Tasks,
        Self::Rule,
    ];

    /// Its kind, in `snake_case`, the same in every language: what a log
    /// and a caller's own message name it by, whatever the message says.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Escape => "escape",
            Self::Links => "links",
            Self::TargetsAsWritten => "targets_as_written",
            Self::Html => "html",
            Self::Sigils => "sigils",
            Self::Mentions => "mentions",
            Self::Fences => "fences",
            Self::Heading => "heading",
            Self::Emphasis => "emphasis",
            Self::Strong => "strong",
            Self::Strike => "strike",
            Self::Bullet => "bullet",
            Self::Tasks => "tasks",
            Self::Rule => "rule",
        }
    }
}

impl ProfileError {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Escape => messages::fault_escape(),
            Self::Links => messages::fault_links(),
            Self::TargetsAsWritten => messages::fault_targets_as_written(),
            Self::Html => messages::fault_html(),
            Self::Sigils => messages::fault_sigils(),
            Self::Mentions => messages::fault_mentions(),
            Self::Fences => messages::fault_fences(),
            Self::Heading => messages::fault_heading(),
            Self::Emphasis => messages::fault_emphasis(),
            Self::Strong => messages::fault_strong(),
            Self::Strike => messages::fault_strike(),
            Self::Bullet => messages::fault_bullet(),
            Self::Tasks => messages::fault_tasks(),
            Self::Rule => messages::fault_rule(),
        }
    }
}

lunarlight_said::says!(ProfileError);

impl std::error::Error for ProfileError {}

/// Whether `profile` keeps all that `own` keeps, as
/// [`Profile::held_to`] says.
pub(crate) fn held_to(profile: &Profile, own: &Profile) -> Result<(), ProfileError> {
    // The sigils a mark may not hold are the profile's, which, once held,
    // are all of `own`'s and perhaps more.
    let marks = Marks(profile.sigils);
    let held = [
        (profile.escape == own.escape, ProfileError::Escape),
        (profile.links == own.links, ProfileError::Links),
        (
            profile.as_written == own.as_written,
            ProfileError::TargetsAsWritten,
        ),
        (profile.html == own.html, ProfileError::Html),
        (
            own.sigils
                .iter()
                .all(|sigil| profile.sigils.contains(sigil)),
            ProfileError::Sigils,
        ),
        (
            own.mentions
                .iter()
                .all(|prefix| profile.mentions.contains(prefix)),
            ProfileError::Mentions,
        ),
        (
            own.fences != Fences::None || profile.fences == Fences::None,
            ProfileError::Fences,
        ),
        (
            marks.heading(profile.heading, own.heading),
            ProfileError::Heading,
        ),
        (
            marks.emphatic(profile.marks.emphasis, own.marks.emphasis),
            ProfileError::Emphasis,
        ),
        (
            marks.emphatic(profile.marks.strong, own.marks.strong),
            ProfileError::Strong,
        ),
        (
            marks.emphatic(profile.marks.strike, own.marks.strike),
            ProfileError::Strike,
        ),
        (
            marks.plain(profile.bullet, own.bullet),
            ProfileError::Bullet,
        ),
        (
            marks.plain(profile.done, own.done) && marks.plain(profile.todo, own.todo),
            ProfileError::Tasks,
        ),
        (marks.plain(profile.rule, own.rule), ProfileError::Rule),
    ];
    match held.into_iter().find(|(kept, _)| !kept) {
        Some((_, fault)) => Err(fault),
        None => Ok(()),
    }
}

/// How a mark is judged: by what it is made of, and by the sigils it may
/// not hold.
struct Marks<'s>(&'s [char]);

impl Marks<'_> {
    /// Whether `heading` is held: bare, wrapped in a mark held as
    /// [`emphatic`](Self::emphatic) holds it, or of hashes where `own`
    /// writes hashes as deep, or of none at all. A target that reads no
    /// headings shows the hashes as they are, where a `#` may start a tag
    /// or a channel's name, so they are written only where `own` writes
    /// them.
    fn heading(&self, heading: Heading, own: Heading) -> bool {
        match (heading, own) {
            (Heading::Bare, _) => true,
            (Heading::Wrapped(mark), Heading::Wrapped(own)) => self.emphatic(Some(mark), Some(own)),
            (Heading::Wrapped(mark), Heading::Bare | Heading::Hashes(_)) => {
                self.emphatic(Some(mark), None)
            }
            (Heading::Hashes(most), Heading::Hashes(own)) => most <= own,
            (Heading::Hashes(most), Heading::Bare | Heading::Wrapped(_)) => most == 0,
        }
    }

    /// Whether `mark`, written around emphasis, strong or struck text or a
    /// heading, is held: none, the one `own` writes in its place, or one
    /// or two of the same `*`, `_` or `~`, which a dialect reads as a mark
    /// and as nothing else. Three are not, as three `~` open a fence at
    /// the start of a line.
    fn emphatic(&self, mark: Option<&str>, own: Option<&str>) -> bool {
        let Some(mark) = mark else {
            return true;
        };
        if Some(mark) == own {
            return true;
        }
        let mut characters = mark.chars();
        match (characters.next(), characters.next(), characters.next()) {
            (Some(first), second, None) => {
                matches!(first, '*' | '_' | '~')
                    && !self.0.contains(&first)
                    && second.is_none_or(|second| second == first)
            }
            _ => false,
        }
    }

    /// Whether `mark`, a bullet, a task's mark or a rule, is held: the one
    /// `own` writes in its place, or made of nothing but [`plain`]
    /// characters, none of them a sigil.
    fn plain(&self, mark: &str, own: &str) -> bool {
        mark == own
            || mark
                .chars()
                .all(|character| plain(character) && !self.0.contains(&character))
    }
}

/// Whether `character` may be in a bullet, a task's mark or a rule that is
/// not the target's own: a space, one of the [`ASCII_MARKS`], or one of
/// the [`SYMBOLS`] outside ASCII.
fn plain(character: char) -> bool {
    if character.is_ascii() {
        return character == ' ' || ASCII_MARKS.contains(&character);
    }
    SYMBOLS.iter().any(|range| range.contains(&character))
}

/// The marks of ASCII punctuation a bullet, a task's mark or a rule may
/// hold: `-`, `*`, `+` and `_`, which write a list or a rule and nothing
/// else, and `=`, `.`, `,`, `;`, `?`, `^` and `%`, which no target reads
/// as markup wherever they stand.
///
/// Every other ASCII character is refused. A letter or a digit could spell
/// an ordered list's number or a name a target reads. Every other mark of
/// punctuation starts or ends a mention, a link, an entity, a code span or
/// an escape somewhere (`@`, `#`, `!`, `$`, `<`, `>`, `[`, `]`, `(`, `)`,
/// `{`, `}`, `&`, `:`, `/`, `|`, a quote, a backtick, a backslash), or a
/// fence, as `~` does.
pub(super) const ASCII_MARKS: [char; 11] = ['-', '*', '+', '_', '=', '.', ',', ';', '?', '^', '%'];

/// The characters outside ASCII a bullet, a task's mark or a rule may hold:
/// the signs and symbols such a mark is drawn with, each of which shows as
/// itself.
///
/// They are named rather than refused one by one, as what is to be refused
/// is open-ended: a character that is not seen, that turns the text's
/// direction or attaches to what follows, and every form a reader may fold
/// into ASCII it would refuse, a full-width `＠`, a vertical `︓` or `︵`, a
/// parenthesised `⑴`. None of these is folded into ASCII by any of
/// Unicode's normalisations, so no reader that normalises text finds a
/// mark of punctuation or a letter in them. That is why three of the
/// mathematical operators are left out: `≠`, `≮` and `≯` are an `=`, a `<`
/// and a `>` with a stroke through them, and decompose into those.
pub(super) const SYMBOLS: [core::ops::RangeInclusive<char>; 26] = [
    // The section sign.
    '\u{00A7}'..='\u{00A7}',
    // The left guillemet and the not sign.
    '\u{00AB}'..='\u{00AC}',
    // The degree sign and the plus-minus sign.
    '\u{00B0}'..='\u{00B1}',
    // The pilcrow and the middle dot.
    '\u{00B6}'..='\u{00B7}',
    // The right guillemet.
    '\u{00BB}'..='\u{00BB}',
    // The multiplication sign.
    '\u{00D7}'..='\u{00D7}',
    // The division sign.
    '\u{00F7}'..='\u{00F7}',
    // The dashes, from the hyphen to the horizontal bar.
    '\u{2010}'..='\u{2015}',
    // The daggers, the bullet and the triangular bullet.
    '\u{2020}'..='\u{2023}',
    // The hyphenation point.
    '\u{2027}'..='\u{2027}',
    // The hyphen bullet.
    '\u{2043}'..='\u{2043}',
    // The black leftwards and rightwards bullets.
    '\u{204C}'..='\u{204D}',
    // The arrows.
    '\u{2190}'..='\u{21FF}',
    // The mathematical operators, `≈` among them, up to `≠`.
    '\u{2200}'..='\u{225F}',
    // Those between `≠` and `≮`.
    '\u{2261}'..='\u{226D}',
    // Those after `≯`.
    '\u{2270}'..='\u{22FF}',
    // The media controls and hourglasses among the technical symbols.
    '\u{23E9}'..='\u{23FA}',
    // Box drawing, block elements, geometric shapes, miscellaneous
    // symbols and dingbats.
    '\u{2500}'..='\u{27BF}',
    // Miscellaneous symbols and arrows: `⬜`, `⭐`.
    '\u{2B00}'..='\u{2BFF}',
    // A joiner between two emoji, as a sequence of them is written.
    '\u{200D}'..='\u{200D}',
    // The variation selectors that ask for text or emoji, `☑︎`, `☑️`.
    '\u{FE0E}'..='\u{FE0F}',
    // Mahjong, domino and playing cards.
    '\u{1F000}'..='\u{1F0FF}',
    // The regional indicators a flag is written with; the enclosed
    // letters and digits before them fold into ASCII.
    '\u{1F1E6}'..='\u{1F1FF}',
    // The enclosed ideographs, which fold into no ASCII.
    '\u{1F200}'..='\u{1F2FF}',
    // The emoji, pictographs, transport, alchemical and geometric
    // symbols and their supplements, skin tones among them.
    '\u{1F300}'..='\u{1F9FF}',
    // Chess symbols and the extended pictographs.
    '\u{1FA00}'..='\u{1FAFF}',
];

#[cfg(test)]
mod tests;
