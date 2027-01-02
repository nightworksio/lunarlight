//! A key whose value may go on past its line, and what may stand between the
//! two, or in place of the value: a tag and an anchor, and what begins a
//! here-document or a here-string.
//!
//! Where two readers of a text would not agree, as a shell, PHP and YAML do not
//! on `<<<word`, the reading that withholds more is taken.

use std::ops::Range;

use super::{Fields, MOST_KEY_BYTES, is_one_of};
use crate::scan::{self, Around, Quote, is_space};

/// A tag that every YAML has, or that a program names by its address, and the
/// one that says nothing: none of them is a password that begins with its
/// sign.
pub(crate) const KNOWN_TAG: &str = r"^!(?:!(?:str|binary|int|float|bool|null|seq|map|set|omap|pairs|timestamp|merge|value|yaml)|<(?:tag:|!)[^ \t>]*>)?$";

/// The line below a key with nothing after it that is no value: an entry of a
/// mapping, which has a key of its own. What is in a list there, or between
/// brackets, is the key's.
pub(crate) const ENTRY: &str = r#"^(?:\?[ \t]|["']?[A-Za-z0-9_./$-]+["']?[ \t]*:(?:[ \t]|$))"#;

/// The words that a here-document is ended with by custom, each alone or
/// several joined by `_`, in either case. Any other may be a secret:
/// `password=<<<hunter2` hands one over.
pub(crate) const DELIMITERS: &[&str] = &[
    "doc", "eod", "eof", "eol", "eom", "eos", "eot", "end", "here", "heredoc", "nowdoc", "text",
    "txt", "sql", "json", "yaml", "yml", "xml", "html", "toml", "ini", "env", "pem", "cert", "key",
    "file", "data", "body", "content", "config", "input", "string", "message", "script",
];

/// A key of a credential, and where what it is given starts: a value that may
/// go on past the line it starts on, which is told once every match of the
/// line is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Opener {
    pub(crate) key: usize,
    /// Where what follows the separator starts, a tag and an anchor included.
    pub(crate) at: usize,
    /// How what it is given is written, which says how a here-document there
    /// ends.
    pub(crate) form: Form,
    /// How far the key is from the margin, where it is the first thing on its
    /// line: then the lines further in than it may be its value.
    pub(crate) indent: Option<usize>,
    /// Whether the header of a block follows it.
    pub(crate) header: bool,
    /// Whether a tag or an anchor may stand before what follows it.
    pub(crate) tagged: bool,
    /// How far from there a word ends that begins as one of them does, and is a key
    /// of its own.
    pub(crate) stop: Option<usize>,
}

/// The tag and the anchor before a value, in either order.
#[derive(Debug, Default)]
pub(crate) struct Properties {
    /// Each word that may be a password that begins with their sign, without it.
    pub(crate) words: Vec<Range<usize>>,
    /// Where what they stand before starts.
    pub(crate) at: usize,
    /// Where the word ends that is neither, and a key of its own.
    pub(crate) stop: Option<usize>,
}

impl Opener {
    /// The argument of a flag named for `key`, which starts at `at`.
    pub(super) const fn after(key: usize, at: usize) -> Self {
        Self {
            key,
            at,
            form: Form::Flag,
            indent: None,
            header: false,
            tagged: false,
            stop: None,
        }
    }
}

/// What is between a key and what it is given: a flag's blank, nothing but a
/// sign, a sign with a blank after it, or the `:` of YAML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    Flag,
    Joined,
    Spaced,
    Yaml,
}

impl Form {
    /// That of a value after a `:` or another sign, which is `apart` from it or not.
    pub(super) const fn of(colon: bool, apart: bool) -> Self {
        if colon {
            Self::Yaml
        } else if apart {
            Self::Spaced
        } else {
            Self::Joined
        }
    }

    /// What a here-document at a value of this form is read by, which `apart`
    /// says a blank is before, on a line that `ends` with it or not, and whose
    /// `last` one starts there.
    pub(crate) fn site(self, apart: bool, ends: bool, last: Option<usize>) -> Site {
        Site {
            form: self,
            spaced: self == Self::Spaced || (self == Self::Yaml && apart),
            ends,
            last,
            within: false,
            reading: Reading::Longer,
        }
    }
}

/// Where a piece of a line stands in it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    /// Whether it is the start of the line.
    pub(crate) starts: bool,
    /// Whether the line ends where it does, and no marker follows.
    pub(crate) ends: bool,
}

impl Fields {
    /// Whether `text` begins with the header of a block, where the line `ends`
    /// with it or not. A marker that follows the sign makes it none:
    /// `|[REDACTED]` stood for a text that began with the sign. In a comment
    /// one says nothing.
    ///
    /// All of it is looked through, as a tag and blanks may be of any length:
    /// once for a line, as one key is its first.
    pub(crate) fn is_header(&self, text: &[u8], ends: bool) -> bool {
        scan::looked(text.len());
        self.below
            .find(text)
            .is_some_and(|header| ends || header.as_bytes().ends_with(b"#"))
    }

    /// Whether `text`, the line below a key, is an entry and no value.
    pub(crate) fn is_entry(&self, text: &[u8]) -> bool {
        scan::looked(text.len());
        self.entry.is_match(text)
    }

    /// The tag and the anchor `text` begins with, in either order, where
    /// something follows them, or nothing does and it is a tag that is known.
    /// The line `ends` where `text` does, or a marker follows. Before the `header` of a
    /// block, each is one whatever it ends with.
    ///
    /// One that ends in the sign of a key may be either. It is the key where `keyed`
    /// says of its end that the rules know it.
    pub(crate) fn properties(
        &self,
        text: &[u8],
        ends: bool,
        header: bool,
        keyed: impl Fn(usize) -> bool,
    ) -> Properties {
        let mut read = Properties::default();
        let signs = if text.starts_with(b"&") { b"&!" } else { b"!&" };
        for sign in signs {
            let rest = text.get(read.at..).unwrap_or_default();
            if rest.first() != Some(sign) {
                break;
            }
            let end = scan::run(rest, |byte| !is_space(byte));
            let word = rest.get(..end).unwrap_or_default();
            let after = rest.get(end..).unwrap_or_default();
            let blank = scan::run(after, is_space);
            let known = self.known_tag.is_match(word);
            // Where the line does not end with it, a marker follows, which
            // the word may go on with.
            let last = after.get(blank).map_or(ends, |next| *next == b'#');
            // No tag and no anchor ends in what ends a word between brackets,
            // or a statement.
            let flow = word.last().is_some_and(|byte| b",;)]}".contains(byte));
            if !known && (last || (!header && flow)) {
                break;
            }
            let end = read.at.saturating_add(end);
            let signed = matches!(word.last(), Some(b':' | b'='));
            if !header && signed && keyed(end) {
                read.stop = Some(end);
                break;
            }
            if !known {
                read.words.push(read.at.saturating_add(1)..end);
            }
            read.at = end.saturating_add(blank);
        }
        read
    }
}

/// How a line that ends a here-document writes its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    /// With nothing before it and nothing after it.
    Exact,
    /// As `Exact`, with tabs before it.
    Tabs,
    /// As `Exact`, with blanks before it.
    Blanks,
    /// With blanks before it, and after it what goes on its statement, as PHP
    /// alone takes it.
    Php,
}

/// What begins at `<<` or `<<<`, in place of a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Here {
    /// Where its word is, or what stands for one.
    pub(crate) word: Range<usize>,
    /// Where its word starts, with its quote.
    pub(crate) from: usize,
    /// Where what is after it starts, its closing quote passed.
    pub(crate) after: usize,
    /// How the lines after it end, where there are any of it.
    pub(crate) ends: Option<Ending>,
    /// Whether its word is one by custom. Another may be a secret, and is gone
    /// once it is withheld: then nothing says where its lines end.
    pub(crate) usual: bool,
    /// Whether its word is written between quotes, so that what is left of it
    /// can be told.
    pub(crate) quoted: bool,
    /// The quote its word is between, where the line does not close it.
    pub(crate) open: Option<Quote>,
    /// What is before it in the command it is handed to, where that is more
    /// than a name.
    command: Option<Range<usize>>,
}

/// What is said of the value that a here-document may stand in place of.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Site {
    form: Form,
    /// Whether a blank is before it, as a shell has none after a name.
    spaced: bool,
    /// Whether the line ends where its bytes do, and no marker follows.
    ends: bool,
    /// Where the last `<<` of the line is, as [`last_here`] has it.
    last: Option<usize>,
    /// Whether what is read starts within a command that is given one, as a
    /// line before began it.
    within: bool,
    /// How its word is read.
    reading: Reading,
}

/// How a word is read where languages do not agree on where it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// As the language that reads on the furthest has it.
    Longer,
    /// As a shell has it, which gives a `<<<` a word too.
    Shorter,
}

impl Site {
    /// The same site, read the shorter way where languages do not agree.
    pub(crate) const fn shorter(self, short: bool) -> Self {
        let reading = if short {
            Reading::Shorter
        } else {
            Reading::Longer
        };
        Self { reading, ..self }
    }

    /// Whether its word is read the shorter way.
    fn is_short(self) -> bool {
        self.reading == Reading::Shorter
    }

    /// The same site within a command that a line before began.
    pub(crate) const fn within(self) -> Self {
        Self {
            within: true,
            ..self
        }
    }
}

/// Where the last `<<` of `line` starts, or the last `<<<` where there is none.
pub(crate) fn last_here(line: &[u8]) -> Option<usize> {
    let mut string = None;
    let mut rest = line;
    while let Some(last) = rest.iter().rposition(|byte| *byte == b'<') {
        scan::looked(rest.len().saturating_sub(last));
        let run = rest.get(..=last)?;
        let start = scan::back(run, |byte| byte == b'<');
        match run.len().saturating_sub(start) {
            2 => return Some(start),
            3 => string = string.or(Some(start)),
            _ => {}
        }
        rest = rest.get(..start)?;
    }
    scan::looked(rest.len());
    string
}

/// Where the command starts in `text` whose output it begins with, in quotes or
/// not, where one does.
pub(crate) fn command_in(text: &[u8]) -> Option<usize> {
    if text.starts_with(b"\"$(") {
        Some(3)
    } else {
        text.starts_with(b"$(").then_some(2)
    }
}

impl Here {
    /// What of it in `line` is withheld: its command, where it has more than a
    /// name, and its word. The word of lines that follow is left where it is
    /// one by custom, and that of a string where it is no value.
    pub(super) fn withheld(self, fields: &Fields, line: &[u8]) -> Vec<Range<usize>> {
        let real = |part: &Range<usize>| fields.real(line, part.clone()).is_some();
        let word = if self.ends.is_some() {
            !self.usual && !self.word.is_empty()
        } else {
            real(&self.word)
        };
        self.command
            .filter(real)
            .into_iter()
            .chain(word.then_some(self.word))
            .collect()
    }
}

/// The here-document or the here-string that is given at `from` in `line`, at
/// once or to a command: `<<EOT`, `<<-EOT`, `<<~EOT`, `<<<word`,
/// `$(cat <<EOT`.
///
/// A shell reads `<<<word` as the word, and PHP as the start of lines. After a
/// flag no PHP is, and after a name with no blank it is only where the word is
/// one by custom and ends its line. The word is withheld but where lines follow
/// and it is one by custom.
pub(crate) fn here_in(line: &[u8], from: usize, site: Site) -> Option<Here> {
    let text = line.get(from..)?;
    let quoted = text.starts_with(b"\"$(");
    let command = match command_in(text) {
        Some(start) => Some(from.saturating_add(start)),
        None => site.within.then_some(from),
    };
    // Where a marker follows, it is what the rest of this stands in: the sign
    // before it is left.
    let cut = |at: usize| at == line.len() && !site.ends;
    if let Some(command) = command
        && cut(command)
    {
        return Some(Here {
            word: command..command,
            from: command,
            after: command,
            ends: None,
            usual: false,
            quoted: false,
            open: None,
            command: None,
        });
    }
    let given = command.filter(|command| site.last.is_some_and(|last| last >= *command));
    let at = given.and(site.last).unwrap_or(from);
    let run = line.get(at..)?;
    let signs = scan::run(run, |byte| byte == b'<');
    let string = signs == 3;
    // A here-string between quotes is a part of what is between them.
    if !(signs == 2 || (string && !(quoted && given.is_some()))) {
        return None;
    }
    let sign = run
        .get(signs)
        .filter(|byte| !string && matches!(byte, b'-' | b'~'));
    let signs = signs.saturating_add(usize::from(sign.is_some()));
    let word = Word::read(line, at.saturating_add(signs), string, site.is_short())?;
    // What is glued to an empty string may be what is given.
    let glued = string && word.quote.is_some();
    if word.range.is_empty() && !cut(word.range.start) && !glued {
        return None;
    }
    let whole = word
        .quote
        .map_or(word.range.end < line.len() || site.ends, |_| word.closed);
    let usual = whole && is_delimiter(line.get(word.range.clone())?);
    let in_command = |ends: Option<Ending>, usual: bool| Here {
        word: word.range.clone(),
        from: word.from,
        after: word.after,
        ends,
        usual,
        quoted: word.quote.is_some(),
        open: word.quote.filter(|_| !word.closed),
        command: given.and_then(|command| more_than_a_name(line, command..at)),
    };
    if string {
        let alone = site.ends
            && line
                .get(word.after..)
                .is_some_and(|rest| unspaced(rest).is_empty());
        let php = given.is_none() && site.form != Form::Flag && !site.is_short();
        return Some(if php && (site.spaced || (usual && alone)) {
            in_command(Some(Ending::Php), usual && alone)
        } else {
            in_command(None, false)
        });
    }
    let apart = given.is_none() && site.form != Form::Flag && site.spaced;
    let ends = match sign {
        None => Ending::Exact,
        Some(b'-') if !apart => Ending::Tabs,
        Some(_) => Ending::Blanks,
    };
    Some(in_command(Some(ends), usual))
}

/// A word after `<<`, as a shell reads one.
struct Word {
    /// Where it is, without its quotes.
    range: Range<usize>,
    /// Where it starts with its quote.
    from: usize,
    /// The quote it is between, and whether that closes on the line.
    quote: Option<Quote>,
    closed: bool,
    /// Where what is after it starts.
    after: usize,
}

impl Word {
    /// The word that starts at `at` in `line`, or past the blanks there, which
    /// ends where a shell has it end where it is read the `short` way. All there is
    /// to the next blank is given to a here-`string`.
    fn read(line: &[u8], at: usize, string: bool, short: bool) -> Option<Self> {
        let text = line.get(at..)?;
        let first = at.saturating_add(scan::run(text, is_space));
        let text = line.get(first..)?;
        // Its quotes are those of a string, so an escaped one within them ends
        // nothing.
        let around = Around {
            short,
            ..Around::default()
        };
        let (quote, skipped) = match scan::opening(text, around) {
            Some((quote, start)) => (Some(quote), start),
            None => (None, usize::from(text.starts_with(b"\\"))),
        };
        let start = first.saturating_add(skipped);
        let text = line.get(start..)?;
        let close = quote.and_then(|quote| scan::closing(text, quote));
        let closed = close.is_some();
        let end = match quote {
            Some(_) => text.len(),
            None => scan::run(text, |byte| {
                !b" \t\"'".contains(&byte) && (string || !b";|&)<>,".contains(&byte))
            }),
        };
        let close = close.unwrap_or(end..end);
        Some(Self {
            range: start..start.saturating_add(close.start),
            from: first,
            quote,
            closed,
            after: start.saturating_add(close.end),
        })
    }
}

/// The `command` in `line` without the blanks it ends with, where it is more
/// than the name of one.
fn more_than_a_name(line: &[u8], command: Range<usize>) -> Option<Range<usize>> {
    let text = line.get(command.clone())?;
    let text = text.get(..scan::back(text, is_space))?;
    let name = unspaced(text);
    let more = scan::run(name, |byte| byte.is_ascii_alphabetic()) < name.len();
    more.then(|| command.start..command.start.saturating_add(text.len()))
}

/// Whether `word` ends a here-document by custom.
fn is_delimiter(word: &[u8]) -> bool {
    // None is as long as a name may be.
    word.len() <= MOST_KEY_BYTES
        && word
            .split(|byte| *byte == b'_')
            .all(|part| is_one_of(DELIMITERS, part))
}

/// Where in `line` the `word` is past that ends a here-document as `ends`
/// says, or nothing where the line does not.
pub(crate) fn here_end(line: &[u8], word: &[u8], ends: Ending) -> Option<usize> {
    let start = scan::run(line, |byte| match ends {
        Ending::Exact => false,
        Ending::Tabs => byte == b'\t',
        Ending::Blanks | Ending::Php => is_space(byte),
    });
    let after = line.get(start..)?.strip_prefix(word)?;
    let last = match ends {
        Ending::Php => after
            .first()
            .is_none_or(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_'),
        Ending::Exact | Ending::Tabs | Ending::Blanks => after.is_empty(),
    };
    last.then(|| line.len().saturating_sub(after.len()))
}

/// `text` without the blanks it begins with.
fn unspaced(text: &[u8]) -> &[u8] {
    text.get(scan::run(text, is_space)..).unwrap_or_default()
}
