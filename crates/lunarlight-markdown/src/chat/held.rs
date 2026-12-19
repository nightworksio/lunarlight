//! Whether a profile a caller gives writes a target's markup as safely as
//! the target's own profile does.
//!
//! A profile's marks, its bullet, its task marks and its rule are written
//! into a message as they are given, never escaped: they are markup, and
//! escaping them would show them as text. So a mark is where a caller
//! could write a mention, a link or a character that undoes the escape
//! after it, and a profile held to the target's own is held to marks that
//! can write none of those.

use core::fmt;

use super::profile::{Fences, Heading, Profile};

/// What a profile does otherwise than the one it is held to, as
/// [`Profile::held_to`] finds it: the first of these, in the order they
/// are declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Fault {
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

impl Fault {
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

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Escape => "the profile escapes text otherwise",
            Self::Links => "the profile writes links otherwise",
            Self::TargetsAsWritten => "the profile shows a link's target otherwise",
            Self::Html => "the profile writes HTML otherwise",
            Self::Sigils => "the profile leaves a sigil whole that is to be broken",
            Self::Mentions => "the profile keeps a mention's link as a link",
            Self::Fences => "the profile fences code that is to be escaped",
            Self::Heading => "the profile's heading mark is not one held",
            Self::Emphasis => "the profile's emphasis mark is not one held",
            Self::Strong => "the profile's strong mark is not one held",
            Self::Strike => "the profile's strike mark is not one held",
            Self::Bullet => "the profile's bullet is not one held",
            Self::Tasks => "the profile's task mark is not one held",
            Self::Rule => "the profile's rule is not one held",
        })
    }
}

impl std::error::Error for Fault {}

/// Whether `profile` keeps all that `own` keeps, as
/// [`Profile::held_to`] says.
pub(crate) fn held_to(profile: &Profile, own: &Profile) -> Result<(), Fault> {
    // The sigils a mark may not hold are the profile's, which, once held,
    // are all of `own`'s and perhaps more.
    let marks = Marks(profile.sigils);
    let held = [
        (profile.escape == own.escape, Fault::Escape),
        (profile.links == own.links, Fault::Links),
        (
            profile.as_written == own.as_written,
            Fault::TargetsAsWritten,
        ),
        (profile.html == own.html, Fault::Html),
        (
            own.sigils
                .iter()
                .all(|sigil| profile.sigils.contains(sigil)),
            Fault::Sigils,
        ),
        (
            own.mentions
                .iter()
                .all(|prefix| profile.mentions.contains(prefix)),
            Fault::Mentions,
        ),
        (
            own.fences != Fences::None || profile.fences == Fences::None,
            Fault::Fences,
        ),
        (
            marks.emphatic(wrapping(profile.heading), wrapping(own.heading)),
            Fault::Heading,
        ),
        (
            marks.emphatic(profile.marks.emphasis, own.marks.emphasis),
            Fault::Emphasis,
        ),
        (
            marks.emphatic(profile.marks.strong, own.marks.strong),
            Fault::Strong,
        ),
        (
            marks.emphatic(profile.marks.strike, own.marks.strike),
            Fault::Strike,
        ),
        (marks.plain(profile.bullet, own.bullet), Fault::Bullet),
        (
            marks.plain(profile.done, own.done) && marks.plain(profile.todo, own.todo),
            Fault::Tasks,
        ),
        (marks.plain(profile.rule, own.rule), Fault::Rule),
    ];
    match held.into_iter().find(|(kept, _)| !kept) {
        Some((_, fault)) => Err(fault),
        None => Ok(()),
    }
}

/// The mark `heading` is wrapped in, where it is wrapped in one.
const fn wrapping(heading: Heading<'_>) -> Option<&str> {
    match heading {
        Heading::Wrapped(mark) => Some(mark),
        Heading::Bare | Heading::Hashes(_) => None,
    }
}

/// How a mark is judged: by what it is made of, and by the sigils it may
/// not hold.
struct Marks<'s>(&'s [char]);

impl Marks<'_> {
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
/// not the target's own: a space, a `-`, `*`, `+` or `_`, which write a
/// list or a rule and nothing else, or a character outside ASCII that
/// shows as itself.
///
/// Every other ASCII character is refused: a letter or a digit could spell
/// an ordered list's number or a name a target reads, and every other
/// mark of punctuation starts a mention, a link, an entity, a code span or
/// an escape somewhere (`@`, `#`, `!`, `<`, `[`, `(`, `&`, `:`, a
/// backtick, a backslash), or a fence, as `~` does. Outside ASCII, what is
/// refused is what does not show as itself: a line's end or any space but
/// the one, a control, a character that is not seen or that turns the
/// text's direction, and the full-width and small forms of ASCII, which
/// some readers read as the ASCII they stand for, `＠` as `@`.
fn plain(character: char) -> bool {
    if character.is_ascii() {
        return matches!(character, ' ' | '-' | '*' | '+' | '_');
    }
    let unseen = matches!(
        character,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FEFF}'
    );
    let folded = matches!(character, '\u{FE50}'..='\u{FE6B}' | '\u{FF01}'..='\u{FF5E}');
    !(character.is_whitespace() || character.is_control() || unseen || folded)
}

#[cfg(test)]
mod tests;
