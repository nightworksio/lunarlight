//! Why a request could not be written or a forge's answer was refused.

use std::fmt;
use std::time::Duration;

use lunarlight_crypto::CryptoError;
use lunarlight_http::{Credential, HttpError, ServiceAnswer, TooLong, UnansweredKind};
use lunarlight_secret::withheld::Quoted;

/// What went wrong.
///
/// None of them holds what was refused. An issue, a branch's name and a
/// forge's answer may hold anything whoever wrote them put there, so an
/// error says what kind of thing was wrong, with the status, the origin, the
/// wait or the forge's own words where those help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// An API's base is not the URL of a host over HTTPS, or over HTTP to
    /// this machine, with no login, query or fragment; or the page a check
    /// links to is no `https` or `http` URL.
    BadUrl,
    /// A token is empty, or holds a byte that is not printable ASCII or a
    /// space, or a space at an end, so its header cannot carry it as it is
    /// written.
    BadToken,
    /// A repository's path is not names joined by `/`, as many as its forge
    /// takes, none of them empty, `.` or `..`, or it is longer than is read.
    BadRepository,
    /// A tag, a branch or a commit named in a path is empty, `.` or `..`, or
    /// longer than is read; a branch to be made has a name git gives no
    /// branch; a number asked for is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER); or an annotation's line or
    /// column is none, or ends before it starts.
    BadName,
    /// A file's path is empty, starts or ends with `/`, holds an empty,
    /// `.` or `..` name or a NUL, or is longer than
    /// [`MOST_FILE_PATH`](crate::MOST_FILE_PATH); or a path
    /// [`Api::asking`](crate::Api::asking) is handed is none below the API.
    BadPath,
    /// A title, a comment, a commit's message, a pull request's branch, a
    /// change of files or an app's issuer is empty, or a batch names no
    /// repository; or a check's name, title, summary or message is blank,
    /// or a change of a check run names nothing, or annotations with no
    /// output.
    Empty,
    /// A change names more files than
    /// [`MOST_CHANGED`](crate::MOST_CHANGED), or names one twice; or a
    /// batch asks more repositories, releases or tags than one GraphQL
    /// query takes.
    TooMany,
    /// The forge's API cannot do what was asked of it.
    Unsupported,
    /// An answer, or a webhook delivery's body, is not the JSON it should
    /// be.
    Malformed,
    /// An answer's body is longer than the request reads, or a webhook
    /// delivery's than [`EventLimits`](crate::EventLimits) reads; a
    /// listing a kept item is looked for in is longer than its limits read;
    /// the login, the name, the address or the list of addresses of the
    /// account a token is, is longer than is read; or a text a check is
    /// written with is longer than its forge takes.
    TooLong,
    /// A `Link` of a listing is not written as RFC 8288 says.
    BadLink,
    /// A listing's next page is outside the API it was asked of, where the
    /// token would follow it.
    Elsewhere,
    /// The forge asks for a token: none was given, or the one given was
    /// refused.
    Unauthorized,
    /// The token may not do what was asked.
    Forbidden,
    /// The forge's rate limit was reached, whatever status it answered
    /// with: GitHub's GraphQL API answers `200`, and lists the refusal
    /// among its errors.
    RateLimited,
    /// What was read at a path is not a file: a directory, a link or a
    /// submodule.
    NotAFile,
    /// A write compared what it names with what the branch holds, and they
    /// differ: a file changed since it was read, is there where it was to
    /// be made or is gone, a branch to be made is there, or the branch
    /// moved on while the commit was made. Nothing was written; what is
    /// there now is read again before a write is tried again.
    Conflict,
    /// What a write names is not there: the repository, the branch, the
    /// commit a branch is made from, the run or the job started again, the
    /// variable, the pull request handed to a merge queue, the commit a
    /// check is reported on, or the check run changed; or the project or
    /// the connection a listing's later GraphQL page names, gone while it
    /// was read.
    Missing,
    /// A webhook delivery's headers name no forge's event: none of
    /// `X-GitHub-Event`, `X-Gitlab-Event`, `X-Forgejo-Event` and
    /// `X-Gitea-Event`, or not the one of the forge it was read as.
    NotAnEvent,
    /// GitHub answered an app with an installation token that is empty, or
    /// that a header cannot carry as it is written: it is no token, and
    /// nothing is asked with it.
    NoToken,
    /// An app's JWT could not be signed: the signer refused its key, as
    /// [`Error::crypto`] says, or the time it was signed at is too near the
    /// first or the last a timestamp holds for the JWT to begin and end.
    Unsigned,
    /// The forge took the request and declined to do it, saying why in a
    /// body it answered beside a success's status: GitHub's GraphQL API
    /// does so for a merge queue's change it will not make, and GitLab's
    /// older cancel of an automatic merge for one it has none of.
    Declined,
    /// The forge answered with a status this does not read as an answer.
    Answered,
    /// Nothing answered, as the client's [`UnansweredKind`] says.
    Unanswered(UnansweredKind),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadUrl => "bad_url",
            Self::BadToken => "bad_token",
            Self::BadRepository => "bad_repository",
            Self::BadName => "bad_name",
            Self::BadPath => "bad_path",
            Self::Empty => "empty",
            Self::TooMany => "too_many",
            Self::Unsupported => "unsupported",
            Self::Malformed => "malformed",
            Self::TooLong => "too_long",
            Self::BadLink => "bad_link",
            Self::Elsewhere => "elsewhere",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::RateLimited => "rate_limited",
            Self::NotAFile => "not_a_file",
            Self::Conflict => "conflict",
            Self::Missing => "missing",
            Self::NotAnEvent => "not_an_event",
            Self::NoToken => "no_token",
            Self::Unsigned => "unsigned",
            Self::Declined => "declined",
            Self::Answered => "answered",
            Self::Unanswered(_) => "unanswered",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadUrl => {
                "the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own"
            }
            Self::BadToken => Credential::REFUSED,
            Self::BadRepository => {
                "the repository's path is not the names its forge takes, joined by `/`"
            }
            Self::BadName => {
                "the tag, branch, commit, marker or number names nothing a forge is asked for"
            }
            Self::BadPath => "the path is not names joined by `/`, none of them empty",
            Self::Empty => {
                "the title, the comment, the message, the branch, the change, the app's issuer or the batch is empty"
            }
            Self::TooMany => "the change names more files than one commit takes, or one twice, or the batch asks more than one query takes",
            Self::Unsupported => "the forge's API cannot do what was asked",
            Self::Malformed => "the forge's answer is not the JSON it should be",
            Self::TooLong => "the forge's answer is longer than is read",
            Self::BadLink => "the listing's links are not written as RFC 8288 says",
            Self::Elsewhere => "the listing's next page is outside the API it was asked of",
            Self::Unauthorized => "the forge asks for a token that was not given or was refused",
            Self::Forbidden => "the token may not do what was asked",
            Self::RateLimited => "the forge's rate limit was reached",
            Self::NotAFile => "what is at the path is not a file",
            Self::Conflict => "the branch holds other than the write expected",
            Self::Missing => "what the write or the listing names is not there",
            Self::NotAnEvent => "the delivery's headers name no forge's event",
            Self::NoToken => "the forge answered with no token a header can carry",
            Self::Unsigned => "the app's JWT could not be signed",
            Self::Declined => "the forge declined to do what was asked",
            Self::Answered => "the forge answered with a status that is no answer to what was asked",
            Self::Unanswered(_) => "nothing answered",
        })
    }
}

/// Why something was refused, with what the forge said where it said
/// anything that is part of the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    /// What the forge answered, or why nothing did: the status, the wait,
    /// what it said, the limit an answer too long was read within and the
    /// client's account, as every client of a service holds them.
    answered: ServiceAnswer,
    origin: Option<Box<str>>,
    path: Option<Box<str>>,
    detail: Option<&'static str>,
    crypto: Option<Box<CryptoError>>,
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            answered: ServiceAnswer::NONE,
            origin: None,
            path: None,
            detail: None,
            crypto: None,
        }
    }

    /// An error of `kind`, the forge having answered `status`, and said
    /// `said` where it said anything.
    pub(crate) fn answered(kind: Kind, status: u16, said: Option<Quoted>) -> Self {
        Self {
            answered: ServiceAnswer::of(status).saying(said),
            ..Self::new(kind)
        }
    }

    /// The same error, saying how long the forge asked to be left alone.
    pub(crate) fn waiting(self, wait: Option<Duration>) -> Self {
        Self {
            answered: self.answered.waiting(wait),
            ..self
        }
    }

    /// The same error, told as one of `kind`: for a refusal a forge tells
    /// another way in one of its APIs than in the other.
    pub(crate) fn told(self, kind: Kind) -> Self {
        Self { kind, ..self }
    }

    /// The same error, of the file at `path`: the one a write found other
    /// than it expected.
    pub(crate) fn of_file(self, path: &str) -> Self {
        Self {
            path: Some(path.into()),
            ..self
        }
    }

    /// An answer that is not the JSON it should be: [`Kind::Malformed`], of
    /// the member `detail` where it is known.
    pub(crate) const fn malformed(detail: Option<&'static str>) -> Self {
        let mut error = Self::new(Kind::Malformed);
        error.detail = detail;
        error
    }

    /// An error of `kind`, at `origin`: a scheme, a host and any port.
    pub(crate) fn at(kind: Kind, origin: Option<String>) -> Self {
        Self {
            origin: origin.map(String::into_boxed_str),
            ..Self::new(kind)
        }
    }

    /// The client's `error`: nothing answered.
    #[must_use]
    pub fn unanswered(error: HttpError) -> Self {
        let kind = Kind::Unanswered(error.unanswered());
        Self {
            answered: ServiceAnswer::unanswered(error),
            ..Self::new(kind)
        }
    }

    /// The signer's refusal of an app's key: [`Kind::Unsigned`].
    pub(crate) fn unsigned(error: CryptoError) -> Self {
        Self {
            crypto: Some(Box::new(error)),
            ..Self::new(Kind::Unsigned)
        }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What went wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The status the forge answered with, where it answered one that is
    /// part of the reason.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.answered.status()
    }

    /// The origin a listing's next page led to, where that is the reason.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// The file a write found other than it expected, where the forge
    /// answered which: a [`Kind::Conflict`] of a change of several files on
    /// GitHub, whose files are compared one by one.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Which part of an answer, or of a delivery's body, is not the JSON it
    /// should be: the innermost member that is missing, written twice or not
    /// what it is read as, by the name this crate reads it by, `published_at`
    /// or `full_name`. Where several are, it is one of them. It is a name of
    /// this crate's own and never a part of what was answered, which may hold
    /// a secret, so it may be logged. None where the answer is no JSON at all,
    /// where no one member is at fault, and where what one says, such as a
    /// time, is read only after it was.
    #[must_use]
    pub const fn detail(&self) -> Option<&'static str> {
        self.detail
    }

    /// Whether asking again later may be answered otherwise: where nothing
    /// answered a request that was sent, the forge's rate limit was
    /// reached, or the forge failed itself, answering a status of 500 or
    /// more. Anything else would be refused again as it is, until what was
    /// asked, or what is there, changes.
    #[must_use]
    pub const fn transient(&self) -> bool {
        match self.kind {
            Kind::Unanswered(kind) => !kind.refused_before_sending(),
            Kind::RateLimited => true,
            _ => matches!(self.status(), Some(500..)),
        }
    }

    /// How long the forge asked to be left alone, by its `Retry-After` or
    /// the reset of its rate limit, where its rate limit was reached and it
    /// said.
    #[must_use]
    pub const fn retry_after(&self) -> Option<Duration> {
        self.answered.retry_after()
    }

    /// The most bytes of an answer that were read, where it was longer:
    /// the limit that held as the client read it, which may be less than
    /// the request asked for where an egress policy reads less.
    #[must_use]
    pub fn most(&self) -> Option<usize> {
        self.answered.most()
    }

    /// What the forge said of a refusal, with anything that reads as a
    /// credential withheld: a reason a person can act on, such as that a
    /// pull request for the branch is open already.
    #[must_use]
    pub fn said(&self) -> Option<&Quoted> {
        self.answered.said()
    }

    /// The client's account of why nothing answered, where nothing did.
    #[must_use]
    pub fn unanswered_by(&self) -> Option<&HttpError> {
        self.answered.unanswered_by()
    }

    /// The signer's account of why an app's JWT was not signed, where it
    /// refused the key.
    #[must_use]
    pub fn crypto(&self) -> Option<&CryptoError> {
        self.crypto.as_deref()
    }
}

/// An answer longer than is read: [`Kind::TooLong`], named by the limit
/// that held.
impl From<TooLong> for Error {
    fn from(long: TooLong) -> Self {
        Self {
            answered: long.into(),
            ..Self::new(Kind::TooLong)
        }
    }
}

/// Nothing answered: the client's error, as [`Error::unanswered`] keeps
/// it, so that [`run`](crate::run) hands it on as a flow's own.
impl From<HttpError> for Error {
    fn from(error: HttpError) -> Self {
        Self::unanswered(error)
    }
}

/// The reason, then the most bytes that were read, the member that did not
/// read, the status, the origin,
/// the wait and what the forge said, where there are any. A file's path is
/// not shown: it may hold anything its writer put there.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(error) = self.answered.unanswered_by() {
            return write!(f, "{}: {error}", self.kind);
        }
        if let Some(error) = &self.crypto {
            return write!(f, "{}: {error}", self.kind);
        }
        fmt::Display::fmt(&self.kind, f)?;
        if let Some(long) = self.answered.too_long() {
            write!(f, "{}", long.clause())?;
        }
        if let Some(detail) = self.detail {
            write!(f, ": `{detail}` did not read")?;
        }
        if let Some(status) = self.answered.status() {
            write!(f, " ({status})")?;
        }
        if let Some(origin) = &self.origin {
            write!(f, " at {origin}")?;
        }
        if let Some(wait) = self.answered.retry_after() {
            write!(f, "; it resets in {}s", wait.as_secs())?;
        }
        if let Some(said) = self.answered.said() {
            write!(f, ": {said}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_secret::SecretText;

    #[test]
    fn every_kind_has_its_name() {
        let kinds = [
            (Kind::BadUrl, "bad_url"),
            (Kind::BadToken, "bad_token"),
            (Kind::BadRepository, "bad_repository"),
            (Kind::BadName, "bad_name"),
            (Kind::BadPath, "bad_path"),
            (Kind::Empty, "empty"),
            (Kind::TooMany, "too_many"),
            (Kind::Unsupported, "unsupported"),
            (Kind::Malformed, "malformed"),
            (Kind::TooLong, "too_long"),
            (Kind::BadLink, "bad_link"),
            (Kind::Elsewhere, "elsewhere"),
            (Kind::Unauthorized, "unauthorized"),
            (Kind::Forbidden, "forbidden"),
            (Kind::RateLimited, "rate_limited"),
            (Kind::NotAFile, "not_a_file"),
            (Kind::Conflict, "conflict"),
            (Kind::Missing, "missing"),
            (Kind::NotAnEvent, "not_an_event"),
            (Kind::NoToken, "no_token"),
            (Kind::Unsigned, "unsigned"),
            (Kind::Declined, "declined"),
            (Kind::Answered, "answered"),
            (Kind::Unanswered(UnansweredKind::TimedOut), "unanswered"),
        ];
        let mut sentences = std::collections::BTreeSet::new();
        for (kind, name) in kinds {
            let error = Error::new(kind);
            assert_eq!(error.kind(), name);
            assert_eq!(error.reason(), kind);
            assert!(
                sentences.insert(kind.to_string()),
                "{name} says what another says"
            );
        }
    }

    #[test]
    fn a_conflict_names_its_file_and_shows_it_nowhere() {
        let error = Error::new(Kind::Conflict).of_file("notes/a.txt");
        assert_eq!(error.path(), Some("notes/a.txt"));
        assert_eq!(error.to_string(), Error::new(Kind::Conflict).to_string());
        assert_eq!(Error::new(Kind::Conflict).path(), None);
    }

    #[test]
    fn an_answer_not_as_it_should_be_says_where() {
        let error = Error::malformed(Some("full_name"));
        assert_eq!(
            (error.reason(), error.detail()),
            (Kind::Malformed, Some("full_name"))
        );
        assert_eq!(
            error.to_string(),
            "the forge's answer is not the JSON it should be: `full_name` did not read"
        );
        assert_eq!(Error::malformed(None), Error::new(Kind::Malformed));
        assert_eq!(Error::new(Kind::Malformed).detail(), None);
    }

    #[test]
    fn what_may_be_answered_otherwise_later_is_transient() {
        let answered = |status| Error::answered(Kind::Answered, status, None);
        assert!(answered(500).transient());
        assert!(answered(503).transient());
        assert!(!answered(499).transient());
        assert!(!Error::answered(Kind::Conflict, 409, None).transient());
        assert!(!Error::new(Kind::Malformed).transient());
        assert!(Error::new(Kind::RateLimited).transient());
        for (kind, transient) in [
            (UnansweredKind::TimedOut, true),
            (UnansweredKind::Broken, true),
            (UnansweredKind::Unconnected, true),
            (UnansweredKind::Refused, false),
            (UnansweredKind::Unsendable, false),
        ] {
            let error = Error::new(Kind::Unanswered(kind));
            assert_eq!(error.transient(), transient, "{kind:?}");
        }
    }

    #[test]
    fn what_the_forge_answered_is_shown_after_the_reason() {
        let error = Error::answered(
            Kind::RateLimited,
            403,
            Some(Quoted::new("API rate limit exceeded")),
        )
        .waiting(Some(Duration::from_secs(60)));
        assert_eq!(error.status(), Some(403));
        assert_eq!(error.retry_after(), Some(Duration::from_secs(60)));
        assert_eq!(
            error.said().map(Quoted::as_str),
            Some("API rate limit exceeded")
        );
        assert_eq!(
            error.to_string(),
            "the forge's rate limit was reached (403); it resets in 60s: API rate limit exceeded"
        );
        let error = Error::at(Kind::Elsewhere, Some("https://other.example".to_owned()));
        assert_eq!(error.origin(), Some("https://other.example"));
        assert!(error.to_string().ends_with(" at https://other.example"));
        let bare = Error::new(Kind::Empty);
        assert_eq!(
            bare.to_string(),
            "the title, the comment, the message, the branch, the change, the app's issuer or the batch is empty"
        );
        assert_eq!(
            (
                bare.status(),
                bare.origin(),
                bare.retry_after(),
                bare.said()
            ),
            (None, None, None, None)
        );
    }

    #[test]
    fn an_answer_too_long_names_the_limit_that_held() {
        let error = Error::from(TooLong::new(4096));
        assert_eq!((error.reason(), error.most()), (Kind::TooLong, Some(4096)));
        assert_eq!(
            error.to_string(),
            "the forge's answer is longer than is read, which is 4096 bytes"
        );
        assert!(
            Error::from(TooLong::new(1))
                .to_string()
                .ends_with(", which is 1 byte")
        );
        let unbound = Error::from(TooLong::new(usize::MAX));
        assert_eq!(unbound.most(), None);
        assert_eq!(
            unbound.to_string(),
            "the forge's answer is longer than is read"
        );
        assert_eq!(Error::new(Kind::TooLong).most(), None);
    }

    #[test]
    fn an_unanswered_request_keeps_the_client_s_account() {
        let url = SecretText::plain("https://api.github.com/repos/o/r");
        let http = HttpError::new(UnansweredKind::Unconnected, &url, "refused");
        let error = Error::unanswered(http.clone());
        assert_eq!(
            error.reason(),
            Kind::Unanswered(UnansweredKind::Unconnected)
        );
        assert_eq!(error.unanswered_by(), Some(&http));
        assert_eq!(error.to_string(), format!("nothing answered: {http}"));
        assert_eq!(Error::new(Kind::Empty).unanswered_by(), None);
    }
}
