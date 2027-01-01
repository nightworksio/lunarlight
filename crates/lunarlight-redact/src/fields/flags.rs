//! Credentials on a command line.

use std::ops::Range;

use super::{Fields, Found, SHORTEST_PASSWORD, is_one_of, is_word, position, starts_setting};
use crate::keys::Keys;
use crate::scan::{self, is_space};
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
    password: Password,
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

/// The flags of one line.
///
/// A flag is only read where a word starts, and no further than the word after
/// it. So each word is looked at for itself and for the flag before it.
pub(super) struct Flags<'l> {
    fields: &'l Fields,
    line: &'l [u8],
    keys: &'l Keys,
    /// The keys under which a name is a reference, where they are read.
    references: Option<&'l Keys>,
    /// Once a flag has made them matter.
    commands: Option<Commands>,
}

impl<'l> Flags<'l> {
    pub(super) fn new(
        fields: &'l Fields,
        line: &'l [u8],
        keys: &'l Keys,
        references: Option<&'l Keys>,
    ) -> Self {
        Self {
            fields,
            line,
            keys,
            references,
            commands: None,
        }
    }

    /// The value of the flag that starts at `at`, where it is one that has a
    /// credential.
    pub(super) fn read(&mut self, at: usize) -> Option<Found> {
        let (before, from) = self.line.split_at_checked(at)?;
        if before.last().is_some_and(|byte| is_word(*byte)) {
            return None;
        }
        let end = scan::run(from, |byte| is_word(byte) && !b"=,".contains(&byte));
        let flag = from.get(..end)?;
        // A key is compared without its dashes.
        if let Some((key, name)) = position(flag, 0, self.keys) {
            let (line, references) = (self.line, self.references);
            let named = |value: &Range<usize>| {
                let value = line.get(value.clone()).unwrap_or_default();
                spared::named(references, name, value)
            };
            return self
                .named(at.saturating_add(end))
                .filter(|value| !named(value))
                .map(|value| Found::new(key, value));
        }
        let attached = flag.get(..2)?;
        let value = if is_one_of(LOGINS, flag) {
            self.login(at.saturating_add(end), end == 2)
        } else if is_one_of(LOGINS, attached) {
            self.login(at.saturating_add(2), true)
        } else if attached == b"-p" {
            self.password(at.saturating_add(2), flag == b"-p")
        } else {
            None
        }?;
        let (key, _) = position(b"password", 0, self.keys)?;
        Some(Found::new(key, value))
    }

    /// The value after a flag that is named for a key and ends at `end`: the
    /// word after it, unless it is one that is between two flags in a
    /// sentence. It is a value whatever it reads as where a space or a comma
    /// is before it, and it is neither an operator (`= x`, `:=`) nor a setting
    /// of its own (`id=npmrc,src=.npmrc`), and the line does not read as
    /// prose. Elsewhere it is one where it reads as random, or is before a
    /// flag.
    fn named(&mut self, end: usize) -> Option<Range<usize>> {
        let (start, quoted) = self.argument(end).filter(|(start, _)| *start > end)?;
        if let Some(quoted) = quoted {
            return Some(quoted);
        }
        let line = self.line;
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

    /// The `name:password` after a flag that ends at `end`, and is `short`, of
    /// one letter, or a long one.
    fn login(&mut self, end: usize, short: bool) -> Option<Range<usize>> {
        let (start, quoted) = self.argument(end)?;
        let value = quoted.or_else(|| self.word(start))?;
        let text = self.line.get(value.clone())?;
        let colon = scan::run(text, |byte| byte != b':');
        let password = text.get(colon.saturating_add(1)..)?;
        self.fields.real(password, 0..password.len())?;
        let told = password.len() >= SHORTEST_PASSWORD && self.fields.is_random(password);
        let commands = self.commands();
        let given = if short {
            commands.curl
        } else {
            commands.logins
        };
        (told || given).then_some(value)
    }

    /// The password after a `-p` that ends at `end`, and is a flag `alone` or has
    /// something right after it.
    fn password(&mut self, end: usize, alone: bool) -> Option<Range<usize>> {
        let taken = match self.commands().password {
            Password::Never => false,
            Password::Attached => !alone,
            Password::Any => true,
        };
        if taken {
            let (start, quoted) = self.argument(end)?;
            quoted.or_else(|| self.word(start))
        } else {
            None
        }
    }

    /// Where the argument starts after a flag that ends at `end`, and where it is
    /// between its quotes, if it has any. As a command line writes it, and as a
    /// list does: `["--password", "…"]`.
    fn argument(&self, end: usize) -> Option<(usize, Option<Range<usize>>)> {
        let rest = self.line.get(end..)?;
        let gap = scan::run(rest, |byte| !is_word(byte) || byte == b',');
        let start = end.saturating_add(gap);
        if rest.get(gap).is_none_or(|byte| *byte == b'-') {
            return None;
        }
        let before = self.line.get(end..start)?;
        let quote = scan::back(before, |byte| !is_space(byte) && byte != b',');
        let quoted =
            scan::quoted(self.line.get(end.saturating_add(quote)..)?).filter(|_| quote > 0);
        Some((
            start,
            quoted.map(|found| {
                end.saturating_add(quote).saturating_add(found.start)
                    ..end.saturating_add(quote).saturating_add(found.end)
            }),
        ))
    }

    /// The word that starts at `start`, where it can be a value.
    fn word(&self, start: usize) -> Option<Range<usize>> {
        let rest = self.line.get(start..)?;
        let word = self.fields.real(rest, 0..scan::run(rest, is_word))?;
        Some(start..start.saturating_add(word.end))
    }

    /// Which commands the line has in it. Read once for the whole line.
    fn commands(&mut self) -> Commands {
        let line = self.line;
        *self.commands.get_or_insert_with(|| {
            scan::run(line, |_| true);
            let has = |commands: &[&str]| {
                line.split(|byte| !is_word(*byte) || b"/;|&($`".contains(byte))
                    .any(|word| is_one_of(commands, word))
            };
            Commands {
                curl: has(&["curl"]),
                logins: has(LOGIN_COMMANDS),
                password: if has(&["sshpass"]) {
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
