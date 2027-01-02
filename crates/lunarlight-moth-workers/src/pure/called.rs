//! What crosses between a Worker and an object of its own that it calls: a
//! call and its answer, each a text of JSON, which a stub hands over whole.
//!
//! An answer is an object of one of three: `reply`, what the application
//! answered; `failed`, the kind of the failure it answered in its place, with
//! its `reason` and the milliseconds of the `wait` it names; or `refused`, why
//! the object handed the application nothing.
//!
//! The two may run two versions of this crate, either being the older. So a
//! member may be added to an answer, which the other side passes over, and a
//! kind of failure, which it reads as one it does not know. Nothing is taken
//! away, renamed or given another meaning, and there is no fourth answer.
//!
//! A `reason` and why a call was refused cross cut short, as the application
//! writes them at any length: an answer too long to be read would be taken for
//! a reply that is, whose work was done.

use std::fmt;
use std::time::Duration;

use lunarlight_json::{New, Node, Options, Step, parse_unique};
use lunarlight_queue::{MOST_REASON_CHARS, Message, WorkError};
use lunarlight_withheld::Quoted;

/// Why a call to an object was not answered with its reply.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CallError {
    /// The object was not reached, or did not answer. It may have done what it
    /// was asked all the same, so a call made again is one the object can
    /// tell, by an id the call carries.
    Unreached(Quoted),
    /// The application's own answer: why it did not do it, and whether asking
    /// again may have it done.
    Failed(WorkError),
    /// The application did not do it either, and answered a failure this caller
    /// does not read, as an object of a later version may: its kind and its
    /// reason. Whether asking again may have it done is not known.
    Unknown(Quoted),
    /// The object handed the application nothing: it takes no calls, or this
    /// is none it reads, as one of another version of the Worker may be, or
    /// the application did not start. An object of a version that has no calls
    /// at all is [`Unreached`](Self::Unreached), by the runtime's own words.
    Refused(Quoted),
    /// What it answered is no reply this caller reads: one of more than 1 MiB,
    /// or one an object of a later version wrote. The object did what it was
    /// asked, or, where its answer says neither that nor why not, may have. So
    /// asking again may have it done twice.
    Unread(Quoted),
}

impl CallError {
    /// The error's kind, in `snake_case`: `unreached`, `failed`, `unknown`,
    /// `refused` or `unread`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unreached(_) => "unreached",
            Self::Failed(_) => "failed",
            Self::Unknown(_) => "unknown",
            Self::Refused(_) => "refused",
            Self::Unread(_) => "unread",
        }
    }
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreached(said) => write!(f, "the object did not answer the call: {said}"),
            Self::Failed(failure) => write!(f, "the object did not do it: {}", failure.reason()),
            Self::Unknown(said) => write!(
                f,
                "the object did not do it, for a failure this caller does not know: {said}"
            ),
            Self::Refused(why) => write!(f, "the object refused the call: {why}"),
            Self::Unread(why) => write!(f, "the object's answer is no reply: {why}"),
        }
    }
}

impl std::error::Error for CallError {}

/// `value`, compact: the method alone names one lifetime.
fn compact(value: &New<'_>) -> String {
    value.compact()
}

/// `call`, as it crosses to the object.
pub(crate) fn asked<M: Message>(call: &M) -> String {
    call.json(compact)
}

/// The call `asked` is, or why it is none.
pub(crate) fn taken<M: Message>(asked: &str) -> Result<M, Quoted> {
    let document = parse_unique(asked, &Options::new()).map_err(Quoted::new)?;
    M::read(document.root()).map_err(Quoted::new)
}

/// What the application `answered`, as it crosses back.
pub(crate) fn replied<M: Message>(answered: Result<M, WorkError>) -> String {
    match answered {
        Ok(reply) => {
            let reply = asked(&reply);
            New::Object(vec![("reply", New::Raw(&reply))]).compact()
        }
        Err(failure) => {
            // A wait longer than the other side reads is the longest it does.
            let wait = failure.named().map(|wait| wait.as_millis());
            let wait = wait.map(|wait| u64::try_from(wait).unwrap_or(u64::MAX));
            let reason = Quoted::excerpt(failure.reason(), MOST_REASON_CHARS);
            let mut members = vec![
                ("failed", New::String(failure.kind())),
                ("reason", New::String(reason.as_str())),
            ];
            if let Some(wait) = wait {
                members.push(("wait", New::from(wait)));
            }
            New::Object(members).compact()
        }
    }
}

/// Why the object handed the application nothing, as it crosses back.
pub(crate) fn refused(why: &str) -> String {
    let why = Quoted::excerpt(why, MOST_REASON_CHARS);
    New::Object(vec![("refused", New::String(why.as_str()))]).compact()
}

/// The failure `node` is, by the `kind` its other side named it: one this side
/// does not know is told by its kind and its reason.
fn failure(kind: &str, node: Node<'_>) -> CallError {
    let reason = node.get(Step::Key("reason"));
    let reason = reason.and_then(|reason| reason.as_str());
    let wait = node.get(Step::Key("wait")).and_then(|wait| wait.as_u64());
    match (kind, reason, wait) {
        ("again", Some(reason), _) => CallError::Failed(WorkError::again(reason)),
        ("never", Some(reason), _) => CallError::Failed(WorkError::never(reason)),
        ("after", Some(reason), Some(wait)) => {
            CallError::Failed(WorkError::after(reason, Duration::from_millis(wait)))
        }
        (kind, reason, _) => {
            let reason = reason.unwrap_or("it gives no reason");
            CallError::Unknown(Quoted::new(format!("{kind}: {reason}")))
        }
    }
}

/// The reply the object sent back as `text`.
///
/// # Errors
///
/// [`CallError::Failed`], [`CallError::Unknown`] and [`CallError::Refused`] as the
/// object said, and [`CallError::Unread`] where it said none, nor a reply.
pub(crate) fn read<M: Message>(text: &str) -> Result<M, CallError> {
    let unread = |why: Quoted| CallError::Unread(why);
    let document = parse_unique(text, &Options::new());
    let document = document.map_err(|error| unread(Quoted::new(error)))?;
    let root = document.root();
    let member = |name| root.get(Step::Key(name));
    if let Some(reply) = member("reply") {
        return M::read(reply).map_err(|unfit| unread(Quoted::new(unfit)));
    }
    if let Some(why) = member("refused").and_then(|why| why.as_str()) {
        return Err(CallError::Refused(Quoted::new(why)));
    }
    if let Some(kind) = member("failed").and_then(|kind| kind.as_str()) {
        return Err(failure(kind, root));
    }
    let why = "it says neither what came of the call nor why";
    Err(unread(Quoted::new(why)))
}

#[cfg(test)]
mod tests {
    use lunarlight_queue::Unfit;

    use super::*;

    /// A name, written as a text.
    #[derive(Debug, PartialEq, Eq)]
    struct Name(String);

    impl Message for Name {
        fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
            write(&New::String(&self.0))
        }

        fn read(node: Node<'_>) -> Result<Self, Unfit> {
            let name = node.as_str().ok_or_else(|| Unfit::new("it is no name"))?;
            Ok(Self(name.to_owned()))
        }
    }

    fn name() -> Name {
        Name("a \"b\"\n\u{e9}".to_owned())
    }

    #[test]
    fn a_call_and_its_reply_are_read_as_they_were_written() {
        assert_eq!(taken(&asked(&name())), Ok(name()));
        assert_eq!(read(&replied(Ok(name()))), Ok(name()));
        let refused = |asked: &str| taken::<Name>(asked).unwrap_err().as_str().to_owned();
        assert!(refused("7").contains("it is no name"));
        // A text that is no JSON is refused before it is a name or none.
        assert!(!refused("\"a").contains("it is no name"));
    }

    #[test]
    fn a_failure_crosses_with_its_wait() {
        for failure in [
            WorkError::again("busy"),
            WorkError::after("busy", Duration::from_millis(1_500)),
            WorkError::never("gone"),
        ] {
            let crossed = read::<Name>(&replied::<Name>(Err(failure.clone())));
            assert_eq!(crossed, Err(CallError::Failed(failure)));
        }
    }

    #[test]
    fn a_reason_of_any_length_is_read_as_why_it_was_not_done() {
        let long = "busy ".repeat(1 << 19);
        let cut = &long[..MOST_REASON_CHARS];
        let crossed = read::<Name>(&replied::<Name>(Err(WorkError::never(&long))));
        assert_eq!(crossed, Err(CallError::Failed(WorkError::never(cut))));
        let crossed = read::<Name>(&refused(&long));
        assert_eq!(crossed, Err(CallError::Refused(Quoted::new(cut))));
    }

    #[test]
    fn a_wait_without_end_crosses_as_the_longest_there_is() {
        let forever = WorkError::after("busy", Duration::MAX);
        let longest = WorkError::after("busy", Duration::from_millis(u64::MAX));
        let crossed = read::<Name>(&replied::<Name>(Err(forever)));
        assert_eq!(crossed, Err(CallError::Failed(longest)));
    }

    #[test]
    fn what_is_no_answer_is_unread_and_a_refusal_says_why() {
        let why = CallError::Refused(Quoted::new("it takes no calls"));
        assert_eq!(read::<Name>(&refused("it takes no calls")), Err(why));
        for text in [
            "",
            "{}",
            r#"{"reply":7}"#,
            r#"{"refused":7}"#,
            r#"{"failed":7,"reason":"busy"}"#,
        ] {
            assert_eq!(read::<Name>(text).unwrap_err().kind(), "unread", "{text}");
        }
    }

    #[test]
    fn a_failure_this_side_does_not_know_is_a_failure_with_its_kind_and_reason() {
        for (text, said) in [
            (r#"{"failed":"soon","reason":"busy","at":7}"#, "soon: busy"),
            (r#"{"failed":"again"}"#, "again: it gives no reason"),
            (r#"{"failed":"after","reason":"busy"}"#, "after: busy"),
            (
                r#"{"failed":"after","reason":"busy","wait":-1}"#,
                "after: busy",
            ),
        ] {
            let unknown = CallError::Unknown(Quoted::new(said));
            assert_eq!(read::<Name>(text), Err(unknown), "{text}");
        }
    }

    /// What an object of the first version answers, as it wrote each. A message
    /// here is never changed, since a side that writes it may still be running:
    /// a change to what crosses adds its own beside them.
    const FIRST: [&str; 5] = [
        r#"{"reply":"tea"}"#,
        r#"{"failed":"again","reason":"busy"}"#,
        r#"{"failed":"after","reason":"busy","wait":1500}"#,
        r#"{"failed":"never","reason":"gone"}"#,
        r#"{"refused":"it takes no calls"}"#,
    ];

    #[test]
    fn the_first_version_and_this_one_read_each_other() {
        let tea = || Name("tea".to_owned());
        let answers = [
            Ok(tea()),
            Err(CallError::Failed(WorkError::again("busy"))),
            Err(CallError::Failed(WorkError::after(
                "busy",
                Duration::from_millis(1_500),
            ))),
            Err(CallError::Failed(WorkError::never("gone"))),
            Err(CallError::Refused(Quoted::new("it takes no calls"))),
        ];
        for (kept, answer) in FIRST.into_iter().zip(answers) {
            // Every member the first version reads is written, and those a
            // later one adds, after them, are passed over.
            let members = kept.strip_suffix('}').unwrap();
            let written = match &answer {
                Ok(reply) => replied(Ok(Name(reply.0.clone()))),
                Err(CallError::Failed(failure)) => replied::<Name>(Err(failure.clone())),
                Err(uncalled) => {
                    assert_eq!(uncalled.kind(), "refused");
                    refused("it takes no calls")
                }
            };
            let after = written.strip_prefix(members).unwrap();
            assert!(after.starts_with([',', '}']), "{written}");
            assert_eq!(read::<Name>(kept), answer);
            assert_eq!(read::<Name>(&format!(r#"{members},"more":[7]}}"#)), answer);
        }
        assert_eq!(asked(&tea()), r#""tea""#);
        assert_eq!(taken(r#""tea""#), Ok(tea()));
    }

    #[test]
    fn each_error_says_what_it_is_and_no_credential() {
        let said = || Quoted::new("password=hunter2");
        for (error, kind) in [
            (CallError::Unreached(said()), "unreached"),
            (
                CallError::Failed(WorkError::again("password=hunter2")),
                "failed",
            ),
            (CallError::Unknown(said()), "unknown"),
            (CallError::Refused(said()), "refused"),
            (CallError::Unread(said()), "unread"),
        ] {
            assert_eq!(error.kind(), kind);
            assert!(error.to_string().starts_with("the object"), "{error}");
            assert!(!format!("{error} {error:?}").contains("hunter2"));
        }
    }
}
