//! Layer 0, base: another system's words, kept with every credential in them
//! withheld.
//!
//! ```
//! use lunarlight_withheld::{Quoted, withheld};
//!
//! let said = "upstream https://ana:not-a-real-one@indexer.example/api refused";
//! let shown = "upstream https://[REDACTED]@indexer.example/api refused";
//! assert_eq!(withheld(said), shown);
//! // An error holds the words in a type only withholding makes.
//! assert_eq!(Quoted::new(said).as_str(), shown);
//! ```
//!
//! A service that fails while authenticating says so with the credential in hand, and
//! that sentence becomes an error's detail, a condition, and a notification. So the
//! withholding happens here, at the one place every such sentence can pass through,
//! rather than at the dozens of call sites that produce them: a rule you have to
//! remember at each of them is a rule that will be forgotten at one.
//!
//! In the lowest layer rather than beside any error model or configuration file:
//! whatever carries a service's own words outward is built above this crate, and it
//! cannot reach up into a crate above itself to have them cleaned. `lunarlight-secret`,
//! whose types hold a credential that is known to be one, stands above it too and
//! hands it on as its `withheld`.
//!
//! Two shapes arrive here and they are told apart by shape. A settings line is
//! a name, a separator and a value, and its name is a name: one word, no
//! spaces, with a value after it rather than a clause. A sentence has a colon
//! in it because English does.
//!
//! Reading the front of a sentence as the name of what follows is how "the
//! indexer refused the key: your subscription has expired" becomes "the indexer
//! refused the key: `[REDACTED]`", a diagnosis with its diagnosis removed, on
//! every such error, every time, and how "Unauthorized: the request was
//! refused" loses its reason to its own first word.
//!
//! So the two directions are balanced differently on purpose. Where there is a
//! name to read, the name decides and withholding is the default: that is the
//! settings surface, and the caller's own allow-list is what answers it,
//! through [`withheld_by`].
//!
//! Where there is no name, there is no list to consult and every rule is a
//! guess about somebody else's words: a guess that fires wrongly destroys the
//! one sentence the operator needed, so [`withheld`] fires only the narrow
//! rules that read as configuration wherever they appear.
//!
//! What a caller chooses is therefore the list and the marker, never the splitting: one
//! line cannot be read as a setting on one surface and as a sentence on another. A rule
//! each call site decides for itself is a rule most of them will decide differently.
//!
//! The marker shown in place of a value is [`REDACTED`] for the functions of this
//! crate. A project that already shows another wording keeps it with a [`Withholder`].
//!
//! Where one credential shown costs more than a name lost, [`Withholder::strict`] withholds
//! what only may be one as well: what follows a path segment that holds a credential's
//! word anywhere, and every run of 20 letters and digits or more that holds both.
//!
//! An error that quotes another system holds its words in a [`Quoted`], which can only
//! be made by withholding them, so every such error withholds by the same rule. A
//! message that is kept to be told in another language is a [`QuotedSaid`], for the
//! same reason.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod address;
mod escaped;
mod jwt;
mod key;
mod logins;
mod names;
mod quoted;
mod said;

pub mod tables;

#[cfg(test)]
mod testing;

pub use address::login;
pub use jwt::JWT;
pub use key::{ESCAPED, KEY_KINDED, KEY_LENGTH, KEY_PREFIXES, KeyPrefix, key_pattern};
pub use names::{
    ACCOUNT_WORDS, CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS, CREDENTIAL_WORDS, WHOLE_WORDS,
    is_a_key_name, is_secret, names_a_key, plain_name,
};
pub use quoted::Quoted;
pub use said::QuotedSaid;

use std::borrow::Cow;

use lunarlight_unicode::is_white_space;

use jwt::jwt_in;
use logins::Logins;

/// What is shown in place of a secret's value.
///
/// One spelling for the whole of Lunarlight, so a reader of a log, a recorded
/// exchange or an error's detail learns one marker, and a scan for it finds
/// every place a value was taken out.
pub const REDACTED: &str = "[REDACTED]";

/// The rules of this crate, with the marker a project shows in place of a value.
///
/// The marker is the one thing about the rules a project words for itself: an operator
/// who has read `(set, not shown)` for years should go on reading it. What decides
/// whether a value is shown is the same for everyone, but that a project may have more
/// withheld with [`strict`](Self::strict), and never less.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Withholder<'a> {
    marker: &'a str,
    strict: bool,
}

impl Default for Withholder<'static> {
    fn default() -> Self {
        Self {
            marker: REDACTED,
            strict: false,
        }
    }
}

impl<'a> Withholder<'a> {
    /// The rules, showing `marker` in place of a value. Nothing where the marker is
    /// empty or only whitespace: a value replaced by nothing reads as a value that was
    /// never there, and a later pass could not tell what an earlier one had taken.
    #[must_use]
    pub fn new(marker: &'a str) -> Option<Self> {
        (!names::trimmed(marker).is_empty()).then_some(Self {
            marker,
            strict: false,
        })
    }

    /// The same rules, withholding what only may be a credential as well, for a surface
    /// where one shown costs more than a name lost:
    ///
    /// - a path segment that holds one of [`CREDENTIAL_WORDS`] anywhere names the next
    ///   one: `/rsskey/<key>` and `/tokenauth/<token>`, and so `/keyboard/layout` too;
    /// - every run of [`KEY_LENGTH`] ASCII letters and digits or more that holds both is
    ///   withheld wherever it stands, in a path with its whole segment. A commit's hash
    ///   and words joined with a number are such runs.
    ///
    /// Whatever the rules withhold without this, they withhold with it.
    #[must_use]
    pub const fn strict(self) -> Self {
        Self {
            strict: true,
            ..self
        }
    }

    /// What is shown in place of a value.
    #[must_use]
    pub fn marker(&self) -> &'a str {
        self.marker
    }

    /// One line of prose as it is safe to show, with the marker words answering about
    /// names.
    ///
    /// The door for text no allow-list can answer for: the technical detail under an
    /// error, a condition, a log line quoted back. A terminal, its scrollback and any
    /// bug report pasted out of it are all the same place as far as a key is concerned:
    /// somewhere it now has to be rotated from.
    #[must_use]
    pub fn withheld(&self, line: &str) -> String {
        self.withheld_by(line, &|name| !is_secret(name))
    }

    /// Every line of `text`, each withheld where it carries a credential.
    #[must_use]
    pub fn withheld_text(&self, text: &str) -> String {
        text.lines()
            .map(|line| self.withheld(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// At most `most_characters` characters of `said`, withheld before it is cut, so
    /// that a credential the excerpt holds part of is withheld whole: a URL's password
    /// is known by the `@` after it, which a cut before it takes away. A character is a
    /// Unicode scalar value.
    ///
    /// The cut is withheld again: what reads as a sentence whole, such as `Session: a b`,
    /// can read as a credential cut short, and is withheld as one, which may make the
    /// excerpt longer than the cut.
    ///
    /// A credential that starts inside the excerpt ends within a few hundred characters
    /// of it, so four times as many, and never fewer than 1024, are read and withheld
    /// before the cut: the rest of a long text is never read.
    ///
    /// A credential can still run past what is read: a JWT of a few kilobytes is known
    /// by the `.` after its claims, which is not read. So where `said` goes on past what
    /// is read, its last word, which that end cuts, is withheld whole wherever the
    /// excerpt reaches into it.
    #[must_use]
    pub fn excerpt(&self, said: &str, most_characters: usize) -> String {
        let mut characters = said.chars();
        let read: String = characters
            .by_ref()
            .take(most_characters.saturating_mul(4).max(1024))
            .collect();
        let read = if characters.next().is_some() {
            self.without_last_word(&read)
        } else {
            read
        };
        let withheld = self.withheld_text(&read);
        let cut: String = withheld.chars().take(most_characters).collect();
        self.withheld_text(&cut)
    }

    /// `read` with its last word, what follows its last white space, as the marker: a
    /// word cut short is read as nothing else could be.
    fn without_last_word(&self, read: &str) -> String {
        let start = read
            .char_indices()
            .rev()
            .find(|(_, character)| is_white_space(*character))
            .map_or(0, |(at, space)| at.saturating_add(space.len_utf8()));
        match read.get(..start) {
            Some(kept) if start < read.len() => format!("{kept}{}", self.marker),
            _ => read.to_owned(),
        }
    }

    /// One line as it is safe to show: a setting whose name is not vouched for keeps
    /// its name and loses its value.
    ///
    /// The separator is whichever of `:` or `=` comes **first**, because either can
    /// appear inside the other's value (a password containing a colon, a key containing
    /// an equals) and splitting on the later one would leave part of the value in the
    /// name and print it.
    ///
    /// What stands before that separator is taken as a name only where it *is* one, and
    /// only where what follows it is a value rather than a clause. Text arriving here
    /// is as often a sentence as a setting, and a sentence's first colon is
    /// punctuation: taking the clause in front of it as the name of what follows
    /// withholds the message instead of the credential, and the message is what the
    /// operator came for. A sentence is read for the credentials inside it instead.
    ///
    /// Which names keep their values is the one question this cannot answer for itself,
    /// so `vouched_for` answers it, and the surface decides which answer it gets. A
    /// settings file is read against the caller's allow-list, where a name nobody has
    /// argued for is withheld, including a name that does not exist yet. Prose is read
    /// against the marker words by [`Withholder::withheld`], because there is no list
    /// to consult about somebody else's sentence. Two surfaces, one splitter: a line
    /// cannot be withheld one way in a log and another way on a settings page.
    #[must_use]
    pub fn withheld_by(&self, line: &str, vouched_for: &dyn Fn(&str) -> bool) -> String {
        self.without_runs(self.withheld_line(line, vouched_for))
    }

    /// [`Self::withheld_by`], but for the runs a strict reading withholds.
    fn withheld_line(&self, line: &str, vouched_for: &dyn Fn(&str) -> bool) -> String {
        // A JWT is known by its shape wherever it stands, before the line is read for a
        // name: no list vouches for one.
        let line = self.without_tokens(line);
        let line = line.as_ref();
        let Some((at, separator)) = line
            .char_indices()
            .find(|(_, character)| *character == ':' || *character == '=')
        else {
            return line.to_owned();
        };
        let (name, rest) = line.split_at(at);
        let value = rest.get(separator.len_utf8()..).unwrap_or_default();
        // A name with nothing after it opens a block rather than setting a value: there
        // is nothing to withhold, and blanking it would corrupt the shape. Nor is there
        // anything left to do where an earlier pass already withheld the value.
        if self.already_withheld(value) {
            return line.to_owned();
        }
        let named = names::trimmed(name);
        let marker = self.marker;
        if names::hides_the_line(named) {
            return format!("{name}{separator} {marker}");
        }
        if !names::reads_as_name(named)
            || !names::reads_as_setting(named, value)
            || vouched_for(named)
        {
            // Not a setting line, or a setting whose value is vouched for. But prose can
            // still carry a credential, and so can a value that is an address: a service
            // that fails while authenticating says so with the credential in hand, and
            // that sentence becomes an error detail, a condition, and a notification.
            return self.withheld_within(line);
        }
        format!("{name}{separator} {marker}")
    }

    /// A value with anything after its question mark withheld.
    ///
    /// The shape that catches people out, and the one a name rule cannot see: a
    /// service's address is worth showing and the key riding in its query string is
    /// not, and the two arrive as one value. Which parameter holds it is not a question
    /// answerable from here. A parameter's name belongs to whoever wrote the service:
    /// `apikey` is only ever caught by the accident of its holding `KEY`, while the
    /// `r=` a Newznab-family indexer authenticates by and a `sid=` session are not
    /// caught at all.
    ///
    /// So the query goes wholesale wherever the value turns up: on the settings
    /// surface, in the URL a transport failure keeps, and inside a sentence that quotes
    /// one. A query nobody reads is a smaller loss than a key everybody can.
    #[must_use]
    pub fn without_query(&self, value: &str) -> String {
        self.queryless(value).into_owned()
    }

    /// [`Self::without_query`], which most values pass as they are.
    fn queryless<'v>(&self, value: &'v str) -> Cow<'v, str> {
        match value.split_once('?') {
            None => Cow::Borrowed(value),
            Some((address, _)) => Cow::Owned(format!("{address}?{}", self.marker)),
        }
    }

    /// A value with every place a URL can carry a credential in withheld: the query, a
    /// fragment of parameters, the login in front of each host, and a path segment that
    /// is a key.
    ///
    /// The login goes whole rather than only the password after its colon. A service
    /// reached as `https://<token>@host` authenticates by the name alone, so a rule
    /// that knew only about passwords would print the token; the URI syntax says where
    /// the login stands, so no guessing is involved in finding it. Every address in the
    /// value loses its login, not only the first: a value can be a list of addresses,
    /// or carry one address inside another's path, and the login in the second is as
    /// much a credential as the one in the first.
    ///
    /// A path segment is the one place here that is read by shape. A key is put in a
    /// path where an API names the thing it acts on by it (`DELETE /Auth/Keys/<key>`
    /// revokes that key) and a tracker's announce address carries a passkey the same
    /// way. So a segment goes where the one in front of it names a credential, and
    /// where it is long and dense enough to read as one on its own. The parameters a
    /// segment may have after a `;` go as the query does, and so does a query whose `?`
    /// was percent-encoded into the path. So does a JWT.
    #[must_use]
    pub fn without_credentials(&self, value: &str) -> String {
        let addressed = self.addressed(value);
        let given = within_path(&addressed, |path| self.without_given(path));
        let shown = self.without_fragment(&self.queryless(&given)).into_owned();
        self.without_runs(shown)
    }

    /// `shown`, what the rules left of a text, without the runs that only may be a key,
    /// where the reading is strict.
    fn without_runs(&self, shown: String) -> String {
        if !self.strict {
            return shown;
        }
        // The marker is the project's own, whatever it holds.
        shown
            .split(self.marker)
            .map(|part| {
                let mut kept = String::with_capacity(part.len());
                for run in key::runs(part) {
                    kept.push_str(if key::is_a_run(run) { self.marker } else { run });
                }
                kept
            })
            .collect::<Vec<_>>()
            .join(self.marker)
    }

    /// The text of a URL, whole or not, with every place it can carry a credential in
    /// withheld.
    ///
    /// Beside [`Self::without_credentials`], which is for any value and so finds an
    /// address by its `://`: what a caller holds as a URL is one without it too. It may
    /// name its host alone, as `//host/path` does, or be a path, or be written wrongly,
    /// as `<name>:<password>@host` without its scheme is, and an error that refuses it
    /// shows it.
    #[must_use]
    pub fn url_without_credentials(&self, url: &str) -> String {
        if address::has_scheme(url) {
            return self.without_credentials(url);
        }
        if let Some(rest) = url.strip_prefix("//") {
            let whole = self.without_credentials(&format!("https://{rest}"));
            return whole.replacen("https:", "", 1);
        }
        self.path_without_credentials(url)
    }

    /// A path held without the address it is of, such as a request's target, with every
    /// place it can carry a credential in withheld, as [`Self::without_credentials`]
    /// withholds them in the whole address: a segment that is a key, the query, a
    /// fragment of parameters, and the login of an address inside it.
    ///
    /// Beside that function and not a use of it, because nothing in a path says it is
    /// one: a value with no `://` in it is prose there, whose slashes part no segments.
    ///
    /// A text that opens with no `/` may be an address written without its scheme, so
    /// what stands before an `@` in it goes as a login does.
    #[must_use]
    pub fn path_without_credentials(&self, path: &str) -> String {
        let (login, path) = match address::login_without_scheme(path) {
            Some(rest) => (self.marker, rest),
            None => ("", path),
        };
        let keyless = self.without_keys(&self.without_logins(path));
        let given = self.without_given(&keyless);
        let queryless = self.queryless(&given);
        let shown = self.without_parameters(&queryless);
        self.without_runs(format!("{login}{shown}"))
    }

    /// A value with a fragment of parameters withheld wholesale, as a query is.
    ///
    /// A sign-in that hands its token back to a page writes it after the `#` rather than
    /// the `?` (`#state=…&access_token=…`), where the browser keeps it from the server
    /// and a log line keeps it from nobody. Only in an address, and only where the
    /// fragment holds a parameter or a key: `#top` and `#/settings` are a place on a page, and
    /// a `#` in prose is a number or a language.
    fn without_fragment<'v>(&self, value: &'v str) -> Cow<'v, str> {
        match value.split_once('#') {
            Some((address, _)) if logins::address(address).is_some() => {
                self.without_parameters(value)
            }
            _ => Cow::Borrowed(value),
        }
    }

    /// The same value with what follows its `#` withheld where it holds a parameter or is
    /// a key.
    fn without_parameters<'v>(&self, value: &'v str) -> Cow<'v, str> {
        match value.split_once('#') {
            Some((address, fragment)) if self.holds_a_credential(fragment) => {
                Cow::Owned(format!("{address}#{}", self.marker))
            }
            _ => Cow::Borrowed(value),
        }
    }

    /// The same value with the login and the path keys of its addresses withheld.
    fn addressed(&self, value: &str) -> String {
        let loginless = self.without_logins(value);
        within_path(&loginless, |path| Cow::Owned(self.without_keys(path))).into_owned()
    }

    /// The same value with the login in front of every host in it withheld, or the
    /// value itself where there is none.
    ///
    /// An address inside another's path may be percent-encoded, and so may the `@` that
    /// closes a login, so each is found in what the value stands for, and what is not
    /// withheld is kept as it is written.
    fn without_logins<'v>(&self, value: &'v str) -> Cow<'v, str> {
        let mut shown = String::new();
        let read = escaped::read(value);
        let (mut written, mut standing) = (Logins::new(value), Logins::new(&read));
        let (mut kept, mut raw, mut stood) = (0_usize, 0_usize, 0_usize);
        let next = |from: usize| {
            let found = logins::address(read.get(from..)?)?;
            Some(from.saturating_add(found))
        };
        while let Some(found) = next(stood) {
            let opens = found.saturating_add("://".len());
            raw = escaped::written_at(value, opens.saturating_sub(stood), raw);
            stood = opens;
            let at = written.ends(raw).or_else(|| {
                let ends = standing.ends(stood)?;
                let at = escaped::written_at(value, ends.saturating_sub(stood), raw);
                // Its segment is read up to the next address, whose own it is not.
                let stops = next(ends).map_or(value.len(), |following| {
                    escaped::written_at(value, following.saturating_sub(ends), at)
                });
                let segment = value.get(raw..stops.min(written.path(at)))?;
                (!address::in_given(segment, at.saturating_sub(raw))).then_some(at)
            });
            if let Some(at) = at {
                shown.push_str(value.get(kept..raw).unwrap_or_default());
                shown.push_str(self.marker);
                let login = escaped::read(value.get(raw..at).unwrap_or_default());
                stood = stood.saturating_add(login.len());
                kept = at;
                raw = at;
            }
        }
        // Of a value without a login nothing was taken yet.
        if shown.is_empty() {
            return Cow::Borrowed(value);
        }
        shown.push_str(value.get(kept..).unwrap_or_default());
        Cow::Owned(shown)
    }

    /// `path`, with its query and its fragment, with every segment that is a key
    /// withheld.
    ///
    /// A segment is read by what it stands for, so `bot<id>%3A<token>` is the key that
    /// `bot<id>:<token>` is, and is withheld as it is written.
    fn without_keys(&self, path: &str) -> String {
        let (path, tail) = address::path_and_tail(path);
        let path = self.without_tokens(path);
        let mut shown = String::with_capacity(path.len().saturating_add(tail.len()));
        let mut announced = Announced::default();
        for (at, segment) in path.split('/').enumerate() {
            if at > 0 {
                shown.push('/');
            }
            let (name, given) = address::name_and_given(segment);
            if is_passed_over(&escaped::read(name)) {
                // An empty segment is none, nor is one a client takes out, and stands
                // between a name and its credential.
                shown.push_str(name);
            } else if announced.next == Next::Credential && !names::is_a_key_name(name) {
                // What follows a credential's name is the credential, whole, whatever it
                // says, but for another name.
                announced = Announced::default();
                shown.push_str(self.withheld_piece(name));
            } else if announced.next == Next::Suspect && !names::is_a_key_name(name) {
                // It goes whole, and what it says of the next is what it says to every
                // reading.
                self.push_pieces(&mut String::new(), name, &mut announced);
                if announced.next == Next::Suspect {
                    announced.next = Next::Any;
                }
                shown.push_str(self.withheld_piece(name));
            } else {
                self.push_pieces(&mut shown, name, &mut announced);
            }
            shown.push_str(given);
        }
        shown.push_str(tail);
        shown
    }

    /// Adds `name`, a segment's, to what is `shown`, with every part of it that is a key
    /// withheld. A `/` that is percent-encoded parts it as one does a path, and
    /// `announced` is what the part in front says of the next.
    fn push_pieces(&self, shown: &mut String, name: &str, announced: &mut Announced) {
        let mut rest = name;
        loop {
            let slash = rest
                .match_indices('%')
                .map(|(at, _)| at)
                .find(|&at| rest.get(at..).is_some_and(opens_with_a_slash));
            let (piece, back) = rest.split_at(slash.unwrap_or(rest.len()));
            let standing = escaped::read(piece);
            let keyed = !is_passed_over(&standing) && self.is_keyed(&standing, announced);
            shown.push_str(if keyed {
                self.withheld_piece(piece)
            } else {
                piece
            });
            let Some((slash, after)) = back.split_at_checked("%2F".len()) else {
                return;
            };
            shown.push_str(slash);
            rest = after;
        }
    }

    /// What is shown of `piece` of a path, a credential: the marker, or `piece` as it is
    /// where it is empty or an earlier pass withheld it.
    fn withheld_piece<'p>(&'p self, piece: &'p str) -> &'p str {
        if self.already_withheld(&escaped::read(piece)) {
            piece
        } else {
            self.marker
        }
    }

    /// `path`, with its query and its fragment, with the parameters of each of its
    /// segments withheld.
    ///
    /// For a value that is a URL, and no part of [`Self::withheld`]: in prose, what
    /// follows a `;` is as often the next pair of a connection string, which the setting
    /// rule reads by its name.
    fn without_given<'v>(&self, path: &'v str) -> Cow<'v, str> {
        let (segments, tail) = address::path_and_tail(path);
        // Parameters open with one of the two, and most paths hold neither.
        if !segments.contains([';', '%']) {
            return Cow::Borrowed(path);
        }
        let mut shown = String::with_capacity(path.len());
        for (at, segment) in segments.split('/').enumerate() {
            if at > 0 {
                shown.push('/');
            }
            let (name, given) = address::name_and_given(segment);
            shown.push_str(name);
            if !given.is_empty() {
                shown.push_str(address::opener(given));
                shown.push_str(self.marker);
            }
        }
        shown.push_str(tail);
        Cow::Owned(shown)
    }

    /// Whether `value` holds nothing left to withhold: it is the marker, left by an
    /// earlier pass over the same text, or nothing at all.
    ///
    /// Text arrives here more than once: a service's words are laundered where they are
    /// read and again where the report carrying them is serialised, and the marker is
    /// not a value.
    ///
    /// It is the whole marker and never a front of it. A project words its own, and a
    /// front of one made of letters is a password somebody has: under a marker of
    /// `hidden`, `password: hid` holds one. A marker an excerpt cut short is written
    /// whole again.
    fn already_withheld(&self, value: &str) -> bool {
        let value = names::trimmed(value);
        value.is_empty() || value == names::trimmed(self.marker)
    }

    /// The words of `line`, where the marker is part of one word, white space and all.
    ///
    /// Read word by word, a marker of several words is withheld in half, and
    /// `api_key: (set, not shown)` comes back as `api_key: (set, not shown) not shown)`
    /// on every pass after the first.
    fn words<'l>(&self, line: &'l str) -> Vec<&'l str> {
        let marker = names::trimmed(self.marker);
        let mut words = Vec::new();
        let (mut start, mut at) = (0_usize, 0_usize);
        while let Some(rest) = line.get(at..)
            && let Some(character) = rest.chars().next()
        {
            if rest.starts_with(marker) {
                at = at.saturating_add(marker.len());
                continue;
            }
            let end = at;
            at = at.saturating_add(character.len_utf8());
            if is_white_space(character) {
                words.extend(line.get(start..end));
                start = at;
            }
        }
        words.extend(line.get(start..));
        words.retain(|word| !word.is_empty());
        words
    }

    /// A line of prose, with any credential embedded in it withheld.
    ///
    /// Scans for the shapes a credential takes when a service quotes one back (a query
    /// string, `api_key=abc123`, `api_key:abc123`, `api_key: abc123`) rather than
    /// treating the whole line as one setting.
    ///
    /// A query string is taken wholesale, because that is where the key nobody spotted
    /// actually lives, riding inside something that reads as an address, and so is a
    /// fragment of parameters in an address, where a sign-in hands a token back to a
    /// page. Every address
    /// in a word also loses the login in front of its host and the keys in its path,
    /// whether or not it carries a query. `http://host:8080/path`, which has neither,
    /// is left alone.
    ///
    /// The rules for one word are applied in turn, each to what the one before it left,
    /// rather than the first that matches answering alone. Each rule withholds one
    /// place and shows the rest of the word as it was written, and the rest can hold
    /// what another rule is for: in `https://ana:<password>@host/v1?apikey=<key>` the
    /// setting rule finds a name ending in `apikey` and shows everything in front of
    /// its equals sign, the password among it. So the address rules go first, since
    /// the login and the path stand in front of every other separator in the word, and
    /// what the setting rule then shows as a name has nothing left in it to withhold.
    /// Then the pairs of the word, each asked as a setting of its own, since the
    /// setting rule reads only the first name in a word. The query and the fragment
    /// rules go last, so that neither keeps anything a setting left in it, and a
    /// second pass over the line finds nothing more to take. A header whose value
    /// is a credential takes the rest of the line with it, since its scheme and its
    /// pairs are words a setting rule cannot read. The rest are a *field* written out
    /// mid-sentence, and that is what those rules look for. The two joined shapes need
    /// nothing more: prose does not put an equals sign or an internal colon inside a
    /// word, so finding one is already finding a setting. The spaced shape does need
    /// more, because a word followed by a colon is how English introduces a clause, and
    /// the marker words are ordinary English: `key`, `password`, `auth`. So there the
    /// name has to be spelled like a field's name rather than like a word, and a clause
    /// keeps its sentence.
    ///
    /// The balance is struck the other way here than on the settings surface, and for a
    /// reason that is not a preference: there, a name is read against a list, and a
    /// value nobody has vouched for is withheld. Here there is no name and no list,
    /// only somebody else's sentence, and a rule firing on the wrong word does not cost
    /// a reader a lookup: it deletes the only account of what went wrong that the
    /// operator is ever shown.
    fn withheld_within(&self, line: &str) -> String {
        let mut safe: Vec<String> = Vec::new();
        let mut redact_next = false;
        for token in self.words(line) {
            if redact_next {
                redact_next = false;
                safe.push(self.marked(token));
                continue;
            }
            // `Authorization: Bearer …`: the scheme is a word and the credential the
            // next one, and a cookie line is a list, so everything after the header
            // goes.
            if token.strip_suffix(':').is_some_and(names::hides_the_line) {
                safe.push(token.to_owned());
                safe.push(self.marker.to_owned());
                break;
            }
            let addressed = self.addressed(token);
            let set = self.joined(&addressed).unwrap_or(addressed);
            let paired = self.paired(&set);
            let queried = self.queried(&paired).unwrap_or(paired);
            let shown = self.without_fragment(&queried);
            if shown != token {
                safe.push(shown.into_owned());
                continue;
            }
            // `api_key: abc123`: the value is the next token along, and only where what
            // stands in front of the colon is a field's name and not a sentence's word.
            redact_next = token
                .strip_suffix(':')
                .is_some_and(|name| is_secret(name) && names::names_a_field(name));
            safe.push(token.to_owned());
        }
        // Rebuilt from tokens, so the original spacing is not preserved; a line that
        // needed nothing withheld is returned untouched rather than reflowed.
        let rebuilt = safe.join(" ");
        if rebuilt.contains(self.marker) {
            rebuilt
        } else {
            line.to_owned()
        }
    }

    /// The value standing where one was announced, withheld, or left as it is where an
    /// earlier pass already withheld it and this one is reading the marker back.
    fn marked(&self, token: &str) -> String {
        if self.already_withheld(token) {
            token.to_owned()
        } else {
            self.marker.to_owned()
        }
    }

    /// One token that is a whole setting, `api_key=abc123` or `api_key:abc123`, with
    /// its value withheld, or nothing where the token is not one.
    ///
    /// No test of how the name is spelled on these two: a token carrying its own
    /// separator is already configuration wherever it turns up, and English does not
    /// write `key=` or `key:` into the middle of a word. The name is taken as it was
    /// written, punctuation and all, so a quoted `'api_key=abc123'` is still caught.
    ///
    /// The value starts at the first `:` or `=` whose name is secret, whichever of the
    /// two that is. Each can stand inside a value written after the other: a key in
    /// base64 ends on `=`, so splitting `api_key:<key>=` at its equals sign shows the
    /// key as part of the name. And each can stand in front of the name: the colon
    /// after an address's scheme names nothing, while the equals sign further on, in
    /// `https://host/v1?apikey=<key>`, does.
    fn joined(&self, token: &str) -> Option<String> {
        let mut separators = [token.find(':'), token.find('=')];
        separators.sort_unstable();
        let (name, rest) = separators
            .into_iter()
            .flatten()
            .filter_map(|at| token.split_at_checked(at))
            .find(|(name, _)| is_secret(name))?;
        let (separator, value) = rest.split_at_checked(1)?;
        (!self.already_withheld(value)).then(|| format!("{name}{separator}{}", self.marker))
    }

    /// A word of pairs, `a=1&token=<token>`, with the value of every pair whose name is
    /// secret withheld.
    ///
    /// The setting rule reads the first name in a word and takes everything after it,
    /// which is right where the first pair is the secret one and says nothing where it
    /// is not. Pairs are joined by `&` in a form and by `;` in a cookie or a path's
    /// parameters, so each piece between them is asked as a setting of its own.
    fn paired(&self, word: &str) -> String {
        word.split_inclusive(['&', ';'])
            .map(|piece| {
                let (pair, end) = piece.split_at(piece.trim_end_matches(['&', ';']).len());
                self.joined(pair)
                    .map_or_else(|| piece.to_owned(), |set| format!("{set}{end}"))
            })
            .collect()
    }

    /// One token carrying a query string, with the query withheld wholesale, or nothing
    /// where the token carries none.
    ///
    /// Asked after the joined shapes and answering what they cannot: a key is
    /// reached by name only where it is the first parameter, because the name read out
    /// of `https://indexer.example/api?t=search&apikey=…` is
    /// `https://indexer.example/api?t`, which holds no marker word and vouches for
    /// everything after it. A client builds that exact address to query an indexer, and
    /// the services around it log the address they failed on.
    ///
    /// Parameters and not a question mark on its own: a question mark with nothing that
    /// reads as a parameter after it is somebody asking a question in a log line.
    fn queried(&self, token: &str) -> Option<String> {
        let (_, query) = token.split_once('?')?;
        query.contains('=').then(|| self.without_query(token))
    }
}

impl Withholder<'_> {
    /// Whether `fragment`, read by what it stands for, holds a parameter or is a key.
    fn holds_a_credential(&self, fragment: &str) -> bool {
        let standing = escaped::read(fragment);
        standing.contains('=')
            || key::reads_as_key(&standing, false)
            || (self.strict && key::holds_a_run(&standing))
    }

    /// Whether `standing`, a part of a path, is a credential, by itself or by what is
    /// `announced` in front of it, which is then what it says of the next. Where only a
    /// strict reading withholds it, it says what it does without that reading.
    fn is_keyed(&self, standing: &str, announced: &mut Announced) -> bool {
        let named = !names::is_a_key_name(standing);
        let sure = (announced.next == Next::Credential && named)
            || key::reads_as_key(before_a_commit(standing, announced.owned), announced.commit)
            || jwt_in(standing, 0).is_some();
        let keyed = sure
            || (announced.next == Next::Suspect && named)
            || (self.strict && key::holds_a_run(standing));
        *announced = Announced {
            next: if !sure && names::names_a_key(standing) {
                Next::Credential
            } else if self.strict && !keyed && names::holds_a_credential_word(standing) {
                Next::Suspect
            } else {
                Next::Any
            },
            commit: !sure && names::names_a_commit(standing),
            owned: !sure,
        };
        keyed
    }

    /// `text` with each JWT in it withheld, as [`JWT`] tells one.
    ///
    /// A JWT turns up bare in a sentence, with no name in front of it to say what it
    /// is, and its shape says it alone. No word of a sentence has that shape, so this
    /// rule fires in prose where the others wait for a name.
    fn without_tokens<'v>(&self, text: &'v str) -> Cow<'v, str> {
        let mut shown = String::new();
        let mut at = 0;
        while let Some(token) = jwt_in(text, at) {
            shown.push_str(text.get(at..token.start).unwrap_or_default());
            shown.push_str(self.marker);
            at = token.end;
        }
        if at == 0 {
            return Cow::Borrowed(text);
        }
        shown.push_str(text.get(at..).unwrap_or_default());
        Cow::Owned(shown)
    }
}

/// What a segment of a path names the next one.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Next {
    /// Nothing that is withheld for it.
    #[default]
    Any,
    /// A credential to a strict reading alone, which is kept apart: what the rules
    /// withhold without that reading, they withhold with it.
    Suspect,
    /// A credential to every reading.
    Credential,
}

/// What a segment of a path says of the next one.
#[derive(Clone, Copy, Default)]
struct Announced {
    /// What it names the next one.
    next: Next,
    /// That forty hexadecimal digits in it are a commit's hash.
    commit: bool,
    /// That it stands behind another that is shown, as a name behind its owner's does.
    owned: bool,
}

/// What stands in front of the `@` in `standing` where a commit's hash follows it, as
/// in `/actions/checkout@<hash>`, and otherwise all of it. What no other segment is in
/// front of is a login as likely, and after the name of a credential, forty hexadecimal
/// digits are that credential. What is in front of the `@` may be one itself.
fn before_a_commit(standing: &str, owned: bool) -> &str {
    standing
        .rsplit_once('@')
        .filter(|(name, hash)| {
            owned && !name.is_empty() && key::is_a_commit(hash) && !names::names_a_key(name)
        })
        .map_or(standing, |(name, _)| name)
}

/// Whether `segment` is none: an empty one, or one that a client takes out of a path.
fn is_passed_over(segment: &str) -> bool {
    matches!(segment, "" | "." | "..")
}

/// Whether `text` opens with a `/` that is percent-encoded.
fn opens_with_a_slash(text: &str) -> bool {
    text.starts_with("%2F") || text.starts_with("%2f")
}

/// `value` with its path as `shown` answers it, where it is an address with a path.
fn within_path<'v>(value: &'v str, shown: impl Fn(&'v str) -> Cow<'v, str>) -> Cow<'v, str> {
    let Some(address::Parts {
        scheme,
        authority,
        path,
    }) = address::parts(value)
    else {
        return Cow::Borrowed(value);
    };
    match shown(path) {
        Cow::Borrowed(_) => Cow::Borrowed(value),
        Cow::Owned(path) => Cow::Owned(format!("{scheme}://{authority}/{path}")),
    }
}

/// One line of prose as it is safe to show, with [`REDACTED`] in place of each
/// credential. See [`Withholder::withheld`].
#[must_use]
pub fn withheld(line: &str) -> String {
    Withholder::default().withheld(line)
}

/// One line as it is safe to show, where `vouched_for` says which names keep their
/// values. See [`Withholder::withheld_by`].
#[must_use]
pub fn withheld_by(line: &str, vouched_for: &dyn Fn(&str) -> bool) -> String {
    Withholder::default().withheld_by(line, vouched_for)
}

/// Every line of `text`, each withheld where it carries a credential. See
/// [`Withholder::withheld_text`].
#[must_use]
pub fn withheld_text(text: &str) -> String {
    Withholder::default().withheld_text(text)
}

/// A value with anything after its question mark withheld. See
/// [`Withholder::without_query`].
#[must_use]
pub fn without_query(value: &str) -> String {
    Withholder::default().without_query(value)
}

/// A value with every place a URL can carry a credential in withheld. See
/// [`Withholder::without_credentials`].
#[must_use]
pub fn without_credentials(value: &str) -> String {
    Withholder::default().without_credentials(value)
}

/// A path held without the address it is of, with every place it can carry a credential
/// in withheld. See [`Withholder::path_without_credentials`].
#[must_use]
pub fn path_without_credentials(path: &str) -> String {
    Withholder::default().path_without_credentials(path)
}

#[cfg(test)]
mod tests;
