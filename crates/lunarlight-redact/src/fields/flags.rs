//! Credentials on a command line.

use std::ops::Range;

use super::opener::{Site, here_in};
use super::{
    Fields, Found, Opener, Read, SHORTEST_PASSWORD, is_one_of, is_word, position, starts_setting,
};
use crate::keys::Keys;
use crate::scan::{self, Around, is_space};
use crate::spared;

/// Flags that take a user and a password, `name:password`.
pub(crate) const LOGINS: &[&str] = &["-u", "-U", "--user", "--proxy-user"];

/// Commands that a long flag of [`LOGINS`] gives a user and a password,
/// `name:password`, whatever the password reads as. A flag of one letter is
/// curl's alone: `rsync -u` and `git push -u` update, `wget -U` names an agent
/// and `ftp -u` uploads.
pub(crate) const LOGIN_COMMANDS: &[&str] = &[
    "curl", "wget", "http", "https", "httpie", "ftp", "lftp", "rsync", "git", "svn",
];

/// Commands whose `-p` has the password right after it, with no space.
pub(crate) const DATABASES: &[&str] = &[
    "mysql",
    "mysqldump",
    "mysqladmin",
    "mysqlimport",
    "mariadb",
    "mariadb-dump",
    "mariadb-admin",
];

/// Words between two flags that a sentence is about.
pub(crate) const BETWEEN: &[&str] = &[
    "or", "and", "with", "without", "before", "after", "not", "plus", "to", "from",
];

/// Words that say a line is about its flags, and not a command that uses
/// them: `Use --password to set one`, `The --password flag is required`.
/// There a word after a flag is a value only where it reads as random or is
/// before another flag.
pub(crate) const PROSE: &[&str] = &["the", "use", "flag", "flags", "option", "options"];

/// Which commands a line has in it that a flag means something to, and
/// whether it reads as prose.
#[derive(Debug, Clone, Copy)]
struct Commands {
    curl: bool,
    logins: bool,
    after_p: Password,
    prose: bool,
}

/// Which argument of a `-p` is a password, by the commands of its line.
#[derive(Debug, Clone, Copy)]
enum Password {
    /// None: no command of the line takes one.
    Never,
    /// The one right after it, with no space, as the [`DATABASES`] take it.
    Attached,
    /// Any, as `sshpass` takes it.
    Any,
}

/// An argument: where it starts, where it does with its quote, if it has one,
/// and where it is between its quotes.
struct Argument {
    start: usize,
    at: usize,
    /// Where a shell has it start, at once after a flag of a letter and past the
    /// blanks after any.
    from: usize,
    quoted: Option<Range<usize>>,
}

/// What the name of a flag ends with that is given a credential by what the
/// command reads.
const STDIN: &[u8] = b"-stdin";

/// A flag that is known for what it takes: where it ends, and what that is.
#[derive(Clone, Copy)]
struct Login {
    end: usize,
    given: Given,
}

/// What a flag that is no key takes.
#[derive(Clone, Copy)]
enum Given {
    Password,
    /// A `name:password`, in a line whose command is `known` to take one.
    Login {
        known: bool,
    },
}

/// The flags of one line.
///
/// A flag is only read where a word starts, and no further than the word after
/// it. So each word is looked at for itself and for the flag before it.
pub(super) struct Flags<'l> {
    fields: &'l Fields,
    pub(super) line: &'l [u8],
    pub(super) keys: &'l Keys,
    /// The keys under which a name is a reference, where they are read.
    pub(super) references: Option<&'l Keys>,
    /// What a here-document that is an argument of the line is read by.
    site: Site,
    /// The word that a flag was read in last.
    read: Range<usize>,
    /// The word that was looked along last, from where a value began in it.
    words: Range<usize>,
    /// What was looked along last for the colon after a name.
    names: Range<usize>,
    /// Once a flag has made them matter.
    commands: Option<Commands>,
}

impl<'l> Flags<'l> {
    pub(super) fn new(
        fields: &'l Fields,
        line: &'l [u8],
        keys: &'l Keys,
        references: Option<&'l Keys>,
        site: Site,
    ) -> Self {
        Self {
            fields,
            line,
            keys,
            references,
            site,
            read: 0..0,
            words: 0..0,
            names: 0..0,
            commands: None,
        }
    }

    /// What the flag says that starts at `at`, where it is one that has a
    /// credential: by what it is known for, and by its name.
    pub(super) fn read(&mut self, at: usize) -> [Option<Read>; 2] {
        let (before, from) = self.line.split_at_checked(at).unwrap_or_default();
        // What is glued to a list or an object is read as a word of its own, and an array
        // of a shell begins with its first word right after `=(`.
        let within = before
            .last()
            .is_some_and(|byte| is_word(*byte) && !b"]}".contains(byte));
        if within && !before.ends_with(b"=(") {
            return [None, None];
        }
        // A word may have a list end at every byte, and is read for a flag once.
        if self.read.contains(&at) {
            return [None, None];
        }
        let length = scan::run(from, |byte| is_word(byte) && !b"=,".contains(&byte));
        let flag = from.get(..length).unwrap_or_default();
        let end = at.saturating_add(length);
        self.read = at.saturating_add(1)..end;
        // `-ps3cret;sshpass` ends as a key does, and that is the name of the next
        // command: what is glued to the flag is its own all the same, and what the
        // name takes is read as well.
        let joined = scan::run(flag, |byte| !b";|&".contains(&byte)) < length;
        // A key is compared without its dashes.
        let key = position(flag, 0, self.keys);
        let known = if joined || key.is_none() {
            self.unnamed(at, flag)
        } else {
            None
        };
        let named = match key {
            Some((key, name)) => self.keyed(end, key, name),
            None if known.is_none() => self.input(end, flag),
            None => None,
        };
        [known, named]
    }

    /// Whether a flag is at `at` that is given a credential.
    pub(super) fn takes(&mut self, at: usize) -> bool {
        self.line.get(at) == Some(&b'-')
            && self
                .read(at)
                .iter()
                .flatten()
                .any(|read| !read.found.is_empty())
    }

    /// What the flag says that ends at `end` and is named `name`, for a `key`.
    fn keyed(&mut self, end: usize, key: usize, name: &[u8]) -> Option<Read> {
        let (line, references) = (self.line, self.references);
        let named = |value: &Range<usize>| {
            let value = line.get(value.clone()).unwrap_or_default();
            spared::named(references, name, value)
        };
        self.given(key, end, |flags, argument| {
            flags.named(end, argument).filter(|value| !named(value))
        })
    }

    /// What the `flag` that ends at `end` says where its command reads a
    /// credential: `--password-stdin <<EOF` is given the password by that.
    fn input(&mut self, end: usize, flag: &[u8]) -> Option<Read> {
        let name = flag.strip_suffix(STDIN)?;
        let (key, _) = position(name, 0, self.keys)?;
        let argument = self.argument(end)?;
        here_in(self.line, argument.at, self.site)?;
        self.given(key, end, |_, _| None)
    }

    /// What the `flag` at `at` says that is known for what it takes, where the line
    /// is one it takes that in.
    fn unnamed(&mut self, at: usize, flag: &[u8]) -> Option<Read> {
        let length = flag.len();
        let end = at.saturating_add(length);
        let attached = flag.get(..2)?;
        let login = if is_one_of(LOGINS, flag) {
            self.login(end, length == 2)
        } else if is_one_of(LOGINS, attached) {
            self.login(at.saturating_add(2), true)
        } else if attached == b"-p" {
            let quoted = matches!(self.line.get(end), Some(b'"' | b'\'' | b'\\'));
            self.password(at.saturating_add(2), flag == b"-p" && !quoted)
        } else {
            None
        }?;
        let (key, _) = position(b"password", 0, self.keys)?;
        self.given(key, login.end, |flags, argument| match login.given {
            Given::Password => flags.whole(argument),
            Given::Login { known } => flags.pair(argument, known),
        })
    }

    /// What is said of the argument after a flag for `key` that ends at `end`,
    /// whose value `value` tells, where it is no here-document.
    fn given(
        &mut self,
        key: usize,
        end: usize,
        value: impl FnOnce(&mut Self, &Argument) -> Option<Range<usize>>,
    ) -> Option<Read> {
        let argument = self.argument(end)?;
        let found = match here_in(self.line, argument.at, self.site) {
            Some(here) => here.withheld(self.fields, self.line),
            None => value(self, &argument).into_iter().collect(),
        };
        Some(Read {
            found: found
                .into_iter()
                .map(|value| Found::new(key, value))
                .collect(),
            opener: Some(Opener::after(key, argument.from)),
        })
    }

    /// The value of a flag that is named for a key and ends at `end`, in its
    /// `argument`: the word, unless it is one that is between two flags in a
    /// sentence. It is a value whatever it reads as where a space or a comma is
    /// before it, and it is neither an operator (`= x`, `:=`) nor a setting of
    /// its own (`id=npmrc,src=.npmrc`), and the line does not read as prose.
    /// Elsewhere it is one where it reads as random, or is before a flag.
    fn named(&mut self, end: usize, argument: &Argument) -> Option<Range<usize>> {
        let start = argument.start;
        let line = self.line;
        if start == end {
            return None;
        }
        if argument.quoted.is_some() {
            return argument.quoted.clone();
        }
        let rest = line.get(start..)?;
        let word = self.word(start)?;
        let text = line.get(word.clone())?;
        let next = rest.get(text.len()..)?;
        let flag = next
            .get(scan::run(next, is_space)..)
            .is_some_and(|next| next.starts_with(b"-"));
        let told = self.fields.is_random(text);
        let spaced = line
            .get(end..start)?
            .iter()
            .any(|byte| is_space(*byte) || *byte == b',');
        let plain = spaced
            && !text.first().is_some_and(|byte| b":=>".contains(byte))
            && !starts_setting(rest)
            && !self.commands().prose;
        (told || (!is_one_of(BETWEEN, text) && (flag || plain))).then_some(word)
    }

    /// A flag that ends at `end` and takes a `name:password`, and is `short`,
    /// of one letter, or a long one: where the line has a command that takes
    /// one so, or its argument reads as one.
    fn login(&mut self, end: usize, short: bool) -> Option<Login> {
        let commands = self.commands();
        let known = if short {
            commands.curl
        } else {
            commands.logins
        };
        let login = Login {
            end,
            given: Given::Login { known },
        };
        let given = known
            || self
                .argument(end)
                .is_some_and(|argument| self.pair(&argument, known).is_some());
        given.then_some(login)
    }

    /// The `name:password` that `argument` is, whatever the password reads as
    /// where the command is `known` to take one.
    fn pair(&mut self, argument: &Argument, known: bool) -> Option<Range<usize>> {
        let value = self.whole(argument)?;
        let colon = reach(self.line, &mut self.names, value.start, |byte| byte != b':');
        // Without a colon in it, the password starts past where it ends.
        let password = self.line.get(colon.saturating_add(1)..value.end)?;
        self.fields.real(password, 0..password.len())?;
        let told = password.len() >= SHORTEST_PASSWORD && self.fields.is_random(password);
        (told || known).then_some(value)
    }

    /// A `-p` that ends at `end`, and is a flag `alone` or has something right
    /// after it, where the line has a command that takes a password so.
    fn password(&mut self, end: usize, alone: bool) -> Option<Login> {
        let taken = match self.commands().after_p {
            Password::Never => false,
            Password::Attached => !alone,
            Password::Any => true,
        };
        taken.then_some(Login {
            end,
            given: Given::Password,
        })
    }

    /// What `argument` is: what is between its quotes, or its word.
    fn whole(&mut self, argument: &Argument) -> Option<Range<usize>> {
        argument
            .quoted
            .clone()
            .or_else(|| self.word(argument.start))
    }

    /// The argument after a flag that ends at `end`. As a command line writes it,
    /// and as a list does: `["--password", "…"]`. At the end of the line, the
    /// word there is empty and no value.
    fn argument(&self, end: usize) -> Option<Argument> {
        let rest = self.line.get(end..)?;
        let gap = scan::run(rest, |byte| !is_word(byte) || byte == b',');
        let start = end.saturating_add(gap);
        let before = self.line.get(end..start)?;
        let quote = scan::back(before, |byte| !is_space(byte) && byte != b',');
        // A shell has it start at the quote that is after the flag, whatever is after
        // that.
        let next = end.saturating_add(scan::run(rest, is_space));
        let letter = end
            .checked_sub(2)
            .is_some_and(|dash| self.line.get(dash) == Some(&b'-'));
        let opened =
            matches!(self.line.get(next), Some(b'"' | b'\'' | b'\\')) && (next > end || letter);
        let given = self.line.get(next..).unwrap_or_default();
        let empty = matches!(given, [one, other, blank, ..] if one == other && is_space(*blank));
        // Right after a flag of a letter, and in a string of its own in a list, a dash
        // may begin what is given.
        let own = if gap == 0 {
            letter
        } else {
            matches!(before.last(), Some(b'"' | b'\''))
                && before.contains(&b',')
                && !is_flag(rest.get(gap..).unwrap_or_default())
        };
        let given = own || (opened && !empty) || self.reads_as_given(before, rest.get(gap..)?);
        // Another flag is no argument, and nor is an empty one.
        if rest.get(gap) == Some(&b'-') && !given {
            return None;
        }
        if quote == 0 {
            return Some(Argument {
                start,
                at: start,
                from: if opened { next } else { start },
                quoted: None,
            });
        }
        let at = end.saturating_add(quote);
        let quoted = scan::quoted(self.line.get(at..)?, Around::default());
        Some(Argument {
            start,
            at,
            from: if opened { next } else { at },
            quoted: quoted
                .map(|found| at.saturating_add(found.start)..at.saturating_add(found.end)),
        })
    }

    /// Whether the dash that `rest` begins with begins what is given to a flag, and no
    /// flag, where `before` is what stands between the two: where that flag is in quotes,
    /// this is the next word of a shell, in quotes or not, and it reads as a password.
    /// Without quotes `mysql --password -h127.0.0.1` asks for the password.
    fn reads_as_given(&self, before: &[u8], rest: &[u8]) -> bool {
        let opening = |byte| matches!(byte, b'"' | b'\'' | b'\\');
        let closed = scan::run(before, opening);
        let after = before.get(closed..).unwrap_or_default();
        let blanks = scan::run(after, is_space);
        let opened = after.get(blanks..).unwrap_or_default();
        // A word right after a flag is not looked along: a flag may begin at each `=(` in it.
        if closed == 0 || blanks == 0 || !opened.iter().copied().all(opening) {
            return false;
        }
        let word = rest.get(..scan::run(rest, is_word)).unwrap_or_default();
        word.len() >= SHORTEST_PASSWORD
            && self.fields.is_random(word)
            && !is_flag(rest)
            && !is_set_flag(word)
    }

    /// The word that starts at `start`, where it can be a value.
    fn word(&mut self, start: usize) -> Option<Range<usize>> {
        let end = reach(self.line, &mut self.words, start, is_word);
        self.fields.real(self.line, start..end)
    }

    /// Which commands the line has in it. Read once for the whole line.
    fn commands(&mut self) -> Commands {
        let line = self.line;
        *self.commands.get_or_insert_with(|| {
            scan::run(line, |_| true);
            let has = |commands: &[&str]| {
                line.split(|byte| !is_word(*byte) || b"/;|&($`]}".contains(byte))
                    .any(|word| is_one_of(commands, word))
            };
            Commands {
                curl: has(&["curl"]),
                logins: has(LOGIN_COMMANDS),
                after_p: if has(&["sshpass"]) {
                    Password::Any
                } else if has(DATABASES) {
                    Password::Attached
                } else {
                    Password::Never
                },
                prose: has(PROSE),
            }
        })
    }
}

/// Where the bytes of `line` that are `like` that end, from `start` on, where `last` is
/// from where that was looked for last and where it ended. A flag may begin within what
/// an earlier one is given (`]-u,]-u,`), and both end at the same place, so that is kept
/// and not looked for again from each.
fn reach(line: &[u8], last: &mut Range<usize>, start: usize, like: impl Fn(u8) -> bool) -> usize {
    if !last.contains(&start) {
        let rest = line.get(start..).unwrap_or_default();
        *last = start..start.saturating_add(scan::run(rest, like));
    }
    last.end
}

/// Whether the word `text` begins with, which is a dash, is another flag: one that
/// takes a credential, or `--name`.
fn is_flag(text: &[u8]) -> bool {
    let word = text.get(..scan::run(text, is_word)).unwrap_or_default();
    let named = word.strip_prefix(b"--").is_some_and(|name| {
        !name.is_empty()
            && name
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
    });
    word == b"-p" || is_one_of(LOGINS, word) || named
}

/// Whether `word` is a flag with what it is given: `--name=value` or `-I/a/path`.
fn is_set_flag(word: &[u8]) -> bool {
    let name = scan::run(word, |byte| byte.is_ascii_alphanumeric() || byte == b'-');
    let next = word.get(name);
    if word.starts_with(b"--") {
        next == Some(&b'=')
    } else {
        name == 2 && next == Some(&b'/')
    }
}
