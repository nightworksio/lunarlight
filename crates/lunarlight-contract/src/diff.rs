//! Two contracts compared: what changed between the contract last
//! released and the one an application builds, and whether each change
//! breaks a client written against the first.
//!
//! A client already out in the world keeps calling the service as it was
//! written to, so a change is judged by what such a client sends and what
//! it reads. It writes the bodies of its requests and the values of its
//! query, and reads the answers:
//!
//! - an operation taken out breaks it; one added does not. One the
//!   contract before says is going, `Operation::retired`, breaks none once
//!   its day has come, which [`diff_on`] is told and [`diff`] never takes
//!   as come;
//! - an operation coming to be going, or no longer going, breaks none, and
//!   nor does another day, but an earlier one: its clients were told the
//!   later;
//! - an `Idempotency-Key` newly required breaks an operation, as a request
//!   without one is refused, and so does one an operation is no longer asked
//!   with, as a client sent a request again and trusted it to be carried out
//!   once; one that a request may come to name, or may leave out, does not;
//! - an operation's name and a parameter of its path's name are not on the
//!   wire as a client checks them, and break none;
//! - an operation of one success that answers another status on success
//!   breaks none, as a client of one success takes any status `2xx` as it.
//!   Where either has several, a client reads each answer by its status, so
//!   a status of success coming to be answered breaks it, and one no longer
//!   answered does not;
//! - a body it does not send coming to be read breaks it, as does a body
//!   of another type; a body no longer read does not;
//! - an answer it reads coming to be nothing breaks it, as does an answer
//!   of another type, on one status of success; an answer coming where
//!   there was none does not;
//! - a body or an answer of one value coming to be a list of its type
//!   breaks it, as does a list coming to be one value: it writes and reads
//!   the other. The type of each item of a list is compared as the type of
//!   one value is;
//! - a file of one content type coming to be of another, or of any,
//!   breaks it, as its caller reads the file as what it was; a file of any
//!   coming to be of one does not;
//! - a parameter of the query coming to be required breaks it, whether new
//!   or given before as one that may be left out; one taken out does not;
//!   one given once coming to be repeated does not, as one value is a list
//!   of one, and one repeated coming to be given once does;
//! - a problem an operation names coming, going or answered on another
//!   status breaks none, as a client takes one it does not name as any
//!   other error;
//! - the kind of a rule a body is held to coming or going breaks none, as
//!   a client takes a reason it does not know as any other. A rule that
//!   refuses what was taken is not told from one that was held to all along
//!   and is named for the first time, so each is a change to be read;
//! - a credential coming to be required breaks it, as does one sent in
//!   another header or as a bearer token where it was not; one no longer
//!   required does not. An operation coming to be sent with it breaks it
//!   where the contract has one; one coming to be public does not;
//! - a webhook the application sends that is no longer sent breaks a
//!   subscriber, who waits for it, as does one whose body is of another
//!   type; one added does not. A subscriber reads its body, so a change of
//!   its type breaks it as one of an answer's type does;
//! - within the types, each change `lunarlight-schema` finds breaks it
//!   where it breaks a writer of a type the client sends, or a reader of
//!   one it reads, as the contract last released uses them. A type is
//!   compared by its name, so a type renamed is one taken out and one
//!   added, and an operation's body or answer named otherwise is of
//!   another type.

use std::collections::BTreeSet;
use std::time::SystemTime;

use lunarlight_http::Keyed;
use lunarlight_said::Message;
use lunarlight_schema::{Model, Rest, Shape, Struct, Type, What, compare};
use lunarlight_shown::Shown;

use crate::contract::Contract;
use crate::messages;
use crate::operation::{Form, Operation, Success, folded};

/// Where a change of the contract's credential is.
const CREDENTIAL: &str = "credential";

/// What a change of a webhook the application sends is at, before its
/// name.
const WEBHOOK: &str = "webhook";

/// What changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Change {
    /// An operation, or a webhook the application sends, is new.
    Added,
    /// An operation, or a webhook the application sends, is gone.
    Removed,
    /// An operation has another name.
    Renamed,
    /// An operation reads a body where it read none.
    BodyAdded,
    /// An operation reads no body where it read one.
    BodyRemoved,
    /// An operation reads a body of another type, or a webhook is sent one.
    BodyRetyped,
    /// An operation reads a list of its body's type where it read one
    /// value of it, or one value where it read a list.
    BodyListChanged,
    /// An operation answers with a body where it answered with none.
    AnswerAdded,
    /// An operation answers with no body where it answered with one.
    AnswerRemoved,
    /// An operation answers with a body of another type.
    AnswerRetyped,
    /// An operation answers with a list of its answer's type where it
    /// answered with one value of it, or with one value where it answered
    /// with a list.
    AnswerListChanged,
    /// An operation answers in another form: JSON read whole, a stream of
    /// events, or a file held in memory or streamed.
    FormChanged,
    /// An operation answers with a file of another content type, of one
    /// where it answered with a file of any, or of any where it answered
    /// with a file of one.
    ContentTypeChanged,
    /// An operation of one success answers another status on it.
    StatusChanged,
    /// An operation of several successes, or of one where it had several,
    /// answers on a status of success it did not answer on, or an operation
    /// declines a request with an answer on a status it did not.
    StatusAdded,
    /// An operation of several successes, or of one where it had several,
    /// no longer answers on a status of success, or an operation no longer
    /// declines a request with an answer on a status.
    StatusRemoved,
    /// An operation reads a parameter of its query that is new.
    QueryAdded,
    /// An operation no longer reads a parameter of its query.
    QueryRemoved,
    /// A parameter of a query that could be left out is always given.
    QueryRequired,
    /// A parameter of a query that was always given may be left out.
    QueryOptional,
    /// A parameter of a query given once is given as many times as it has
    /// texts.
    QueryRepeated,
    /// A parameter of a query given as many times as it has texts is given
    /// once.
    QueryOnce,
    /// An operation names a problem it refuses with that it did not.
    RefusalAdded,
    /// An operation does not name a problem it refuses with that it did.
    RefusalRemoved,
    /// A problem an operation names is answered with another status.
    RefusalStatus,
    /// The contract requires a credential where it required none.
    CredentialAdded,
    /// The contract requires no credential where it required one.
    CredentialRemoved,
    /// The contract's credential is sent in another header, or as a
    /// bearer token where it was not, or the other way.
    CredentialChanged,
    /// An operation is sent with the contract's credential where it was
    /// public.
    Guarded,
    /// An operation is public where it was sent with the contract's
    /// credential.
    Public,
    /// An operation answers a body that is off its type with each place
    /// it is off, where it did not.
    Checked,
    /// An operation does not answer a body that is off its type with each
    /// place it is off, where it did: a client that shows them shows none.
    Unchecked,
    /// An operation names the kind of a rule its body is held to that it
    /// did not.
    RuleAdded,
    /// An operation does not name the kind of a rule its body is held to
    /// that it did.
    RuleRemoved,
    /// An operation is going, where it was not.
    Retired,
    /// An operation is not going, where it was.
    Kept,
    /// An operation goes on another day, or another thing follows it.
    RetirementChanged,
    /// Each request to an operation names an `Idempotency-Key`, where it
    /// named none or could leave it out.
    KeyRequired,
    /// A request to an operation may name an `Idempotency-Key`, where it
    /// named none or could not leave it out.
    KeyOptional,
    /// An operation is asked with no `Idempotency-Key`, where it was: a
    /// request sent again is carried out again.
    KeyRemoved,
    /// A type changed, as `lunarlight-schema` compares two types.
    Type(What),
}

impl Change {
    /// Its name, in `snake_case`; a change of a type is named as
    /// `lunarlight-schema` names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Renamed => "renamed",
            Self::BodyAdded => "body_added",
            Self::BodyRemoved => "body_removed",
            Self::BodyRetyped => "body_retyped",
            Self::BodyListChanged => "body_list_changed",
            Self::AnswerAdded => "answer_added",
            Self::AnswerRemoved => "answer_removed",
            Self::AnswerRetyped => "answer_retyped",
            Self::AnswerListChanged => "answer_list_changed",
            Self::FormChanged => "form_changed",
            Self::ContentTypeChanged => "content_type_changed",
            Self::StatusChanged => "status_changed",
            Self::StatusAdded => "status_added",
            Self::StatusRemoved => "status_removed",
            Self::QueryAdded => "query_added",
            Self::QueryRemoved => "query_removed",
            Self::QueryRequired => "query_required",
            Self::QueryOptional => "query_optional",
            Self::QueryRepeated => "query_repeated",
            Self::QueryOnce => "query_once",
            Self::RefusalAdded => "refusal_added",
            Self::RefusalRemoved => "refusal_removed",
            Self::RefusalStatus => "refusal_status",
            Self::CredentialAdded => "credential_added",
            Self::CredentialRemoved => "credential_removed",
            Self::CredentialChanged => "credential_changed",
            Self::Guarded => "guarded",
            Self::Public => "public",
            Self::Checked => "checked",
            Self::Unchecked => "unchecked",
            Self::RuleAdded => "rule_added",
            Self::RuleRemoved => "rule_removed",
            Self::Retired => "retired",
            Self::Kept => "kept",
            Self::RetirementChanged => "retirement_changed",
            Self::KeyRequired => "key_required",
            Self::KeyOptional => "key_optional",
            Self::KeyRemoved => "key_removed",
            Self::Type(what) => what.name(),
        }
    }
}

/// One change, where it is, and whether it breaks a client.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Difference {
    /// Where it is: `credential`, the contract's; a webhook the
    /// application sends as `webhook` and its name, with ` body` after it
    /// for its type; an operation as its
    /// method and template, `GET /notes/{id}`, with ` body`, ` answer`,
    /// ` answer 202` (an answer on a status where the operation has
    /// several successes, before or after), ` ?name`, ` !CODE` (a problem
    /// it names) or ` body !kind` (a rule its body is held to) after it for a part of it; or a place within a
    /// type, as `lunarlight-schema` writes one, `Note.text`.
    pub at: String,
    /// What changed.
    pub change: Change,
    /// Whether a client written against the contract before is broken by
    /// it.
    pub breaks: bool,
}

/// Every change from one contract to another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    differences: Vec<Difference>,
}

impl Diff {
    /// Every change: of the credential, then each operation of the
    /// contract before, in its order, then each that is new, then the
    /// webhooks likewise, then each change within the types.
    #[must_use]
    pub fn differences(&self) -> &[Difference] {
        &self.differences
    }

    /// Each change that breaks a client.
    pub fn breaking(&self) -> impl Iterator<Item = &Difference> {
        self.differences
            .iter()
            .filter(|difference| difference.breaks)
    }

    /// Whether no change breaks a client: what a release's check asks.
    ///
    /// # Errors
    ///
    /// [`Breaking`], with each change that breaks a client.
    pub fn holds(&self) -> Result<(), Breaking> {
        let differences: Vec<Difference> = self.breaking().cloned().collect();
        if differences.is_empty() {
            Ok(())
        } else {
            Err(Breaking { differences })
        }
    }
}

/// A new contract that breaks a client of the one released before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breaking {
    differences: Vec<Difference>,
}

impl Breaking {
    /// Each change that breaks a client, of which there is one at least.
    #[must_use]
    pub fn differences(&self) -> &[Difference] {
        &self.differences
    }

    /// Its kind, `breaking`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "breaking"
    }
}

impl Breaking {
    /// How many places, and the first, which is shown with nothing hidden in
    /// it: a contract read from a document has the names its writer chose.
    fn message(&self) -> Message<'static> {
        let places = messages::breaking_places(self.differences.len());
        // A breaking diff holds one change at least, so the first is named.
        match self.differences.first() {
            Some(first) => {
                let at = Shown(&first.at).to_string();
                messages::breaking_first(&places, &at, first.change.name()).into_owned()
            }
            None => places,
        }
    }
}

lunarlight_said::says!(Breaking);

impl std::error::Error for Breaking {}

/// Every change from `before`, the contract last released, to `after`.
///
/// An operation is the same where its method and template are, whatever
/// the template's parameters are named.
///
/// It is told no day, so an operation taken out breaks its clients though
/// its day has come: [`diff_on`] is told one.
#[must_use]
pub fn diff(before: &Contract, after: &Contract) -> Diff {
    compared(before, after, None)
}

/// Every change from `before` to `after`, as [`diff`] finds them, at
/// `now`, the instant a clock reads: an operation taken out on the day the
/// contract before gave its clients, or after it, breaks none.
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// use lunarlight_http::Retirement;
/// use lunarlight_contract::{Contract, Operation, diff_on};
///
/// let going = Retirement::read("2026-06-30T00:00:00Z", Some("2027-06-30T00:00:00Z"))?;
/// let released = Contract::new().with(Operation::delete("forget note", "/v1/notes/{id}").retired(going))?;
/// let day = SystemTime::UNIX_EPOCH + Duration::from_secs(1_814_313_600);
/// let before = day - Duration::from_secs(1);
/// assert!(diff_on(&released, &Contract::new(), before).holds().is_err());
/// assert!(diff_on(&released, &Contract::new(), day).holds().is_ok());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn diff_on(before: &Contract, after: &Contract, now: SystemTime) -> Diff {
    compared(before, after, Some(now))
}

/// Every change from `before` to `after`, at `now` where that is known.
fn compared(before: &Contract, after: &Contract, now: Option<SystemTime>) -> Diff {
    let mut differences = Vec::new();
    let mut push = |at: String, change: Change, breaks: bool| {
        differences.push(Difference { at, change, breaks });
    };
    match (&before.carrier, &after.carrier) {
        (None, Some(_)) => push(CREDENTIAL.to_owned(), Change::CredentialAdded, true),
        (Some(_), None) => push(CREDENTIAL.to_owned(), Change::CredentialRemoved, false),
        (Some(was), Some(now)) if was != now => {
            push(CREDENTIAL.to_owned(), Change::CredentialChanged, true);
        }
        _ => {}
    }
    let guarded = after.carrier.is_some();
    for was in &before.operations {
        let at = format!("{} {}", was.method.as_str(), was.template);
        match after.operations.iter().find(|now| same(was, now)) {
            None => push(at, Change::Removed, !gone(was, now)),
            Some(now) => {
                if was.public != now.public {
                    let change = if now.public {
                        Change::Public
                    } else {
                        Change::Guarded
                    };
                    push(at.clone(), change, guarded && !now.public);
                }
                operation(&at, was, now, &mut push);
            }
        }
    }
    for now in &after.operations {
        if !before.operations.iter().any(|was| same(was, now)) {
            let at = format!("{} {}", now.method.as_str(), now.template);
            push(at, Change::Added, false);
        }
    }
    let changes = match (before.model(), after.model()) {
        (Some(was), Some(now)) => compare(was, now)
            .into_iter()
            .map(|change| {
                let what = (change.what, change.breaks_reader, change.breaks_writer);
                (change.at, what)
            })
            .collect(),
        (Some(was), None) => whole(was, What::Removed),
        (None, Some(now)) => whole(now, What::Added),
        (None, None) => Vec::new(),
    };
    sent_out(before, after, &mut push);
    let operations = &before.operations;
    let bodies = operations.iter().filter_map(|was| was.body.as_ref());
    let written = reached(before, bodies);
    let answers = operations.iter().flat_map(Operation::answers_named);
    let read = reached(
        before,
        answers.chain(before.deliveries.iter().map(|was| &was.body)),
    );
    for (at, (what, breaks_reader, breaks_writer)) in changes {
        let ty = at
            .split(['.', '[', '{', '|', '(', ' '])
            .next()
            .unwrap_or_default();
        let breaks =
            (breaks_writer && written.contains(ty)) || (breaks_reader && read.contains(ty));
        push(at, Change::Type(what), breaks);
    }
    Diff { differences }
}

/// Each change of the webhooks `before` sends to those `after` does. A
/// subscriber reads the body of each, and waits for one that is not sent.
fn sent_out(before: &Contract, after: &Contract, push: &mut impl FnMut(String, Change, bool)) {
    for was in &before.deliveries {
        let at = format!("{WEBHOOK} {}", was.name);
        match after.deliveries.iter().find(|now| now.name == was.name) {
            None => push(at, Change::Removed, true),
            Some(now) if now.body != was.body => {
                push(format!("{at} body"), Change::BodyRetyped, true);
            }
            Some(_) => {}
        }
    }
    for now in &after.deliveries {
        if !before.deliveries.iter().any(|was| was.name == now.name) {
            push(format!("{WEBHOOK} {}", now.name), Change::Added, false);
        }
    }
}

/// Whether the day `was` told its clients it goes on has come by `now`.
fn gone(was: &Operation, now: Option<SystemTime>) -> bool {
    let going = was.retirement.as_ref().zip(now);
    going.is_some_and(|(retirement, now)| retirement.is_over(now))
}

/// The change of when `was` goes to when `now` does, one operation at
/// `at`. A client was told the day it was, so an earlier one breaks it.
fn going(at: &str, was: &Operation, now: &Operation, push: &mut impl FnMut(String, Change, bool)) {
    let (change, breaks) = match (&was.retirement, &now.retirement) {
        (None, Some(_)) => (Change::Retired, false),
        (Some(_), None) => (Change::Kept, false),
        (Some(one), Some(other)) if one != other => {
            let days = one.sunset().zip(other.sunset());
            let earlier = days.is_some_and(|(was, now)| now < was);
            (Change::RetirementChanged, earlier)
        }
        _ => return,
    };
    push(at.to_owned(), change, breaks);
}

/// The change of whether `was` is asked with an `Idempotency-Key` to
/// whether `now` is, one operation at `at`.
fn keyed(at: &str, was: &Operation, now: &Operation, push: &mut impl FnMut(String, Change, bool)) {
    let (change, breaks) = match (was.keyed, now.keyed) {
        (None | Some(Keyed::Optional), Some(Keyed::Required)) => (Change::KeyRequired, true),
        (None | Some(Keyed::Required), Some(Keyed::Optional)) => (Change::KeyOptional, false),
        (Some(_), None) => (Change::KeyRemoved, true),
        _ => return,
    };
    push(at.to_owned(), change, breaks);
}

/// Whether `was` and `now` are one operation: one method and one template,
/// whatever its parameters are named.
fn same(was: &Operation, now: &Operation) -> bool {
    was.method == now.method && was.route() == now.route()
}

/// Each change of the body `was` reads to the one `now` does, one
/// operation at `at`: whether it reads one, of which type, one value or a
/// list, whether it is checked, and the rules it is held to.
fn sent(at: &str, was: &Operation, now: &Operation, push: &mut impl FnMut(String, Change, bool)) {
    let body = format!("{at} body");
    match (&was.body, &now.body) {
        (None, Some(_)) => push(body, Change::BodyAdded, true),
        (Some(_), None) => push(body, Change::BodyRemoved, false),
        (Some(one), Some(other)) => {
            if was.body_carried != now.body_carried {
                push(body.clone(), Change::BodyListChanged, true);
            }
            if one != other {
                push(body, Change::BodyRetyped, true);
            }
        }
        (None, None) => {}
    }
    if was.checked != now.checked {
        let (change, breaks) = if now.checked {
            (Change::Checked, false)
        } else {
            (Change::Unchecked, true)
        };
        push(format!("{at} body"), change, breaks);
    }
    let kinds = [
        (&was.rules, &now.rules, Change::RuleRemoved),
        (&now.rules, &was.rules, Change::RuleAdded),
    ];
    for (named, other, change) in kinds {
        for kind in named.iter().filter(|kind| !other.contains(kind)) {
            push(format!("{at} body !{kind}"), change, false);
        }
    }
}

/// Each change from `was` to `now`, one operation, at `at`.
fn operation(
    at: &str,
    was: &Operation,
    now: &Operation,
    push: &mut impl FnMut(String, Change, bool),
) {
    if folded(&was.name) != folded(&now.name) {
        push(at.to_owned(), Change::Renamed, false);
    }
    going(at, was, now, push);
    keyed(at, was, now, push);
    sent(at, was, now, push);
    if let ([one], [other]) = (was.successes.as_slice(), now.successes.as_slice()) {
        let answer = format!("{at} answer");
        if one.status != other.status {
            push(answer.clone(), Change::StatusChanged, false);
        }
        answered(answer, one, other, push);
    } else {
        let statuses: BTreeSet<u16> = was
            .successes
            .iter()
            .chain(&now.successes)
            .map(|success| success.status)
            .collect();
        for status in statuses {
            let answer = format!("{at} answer {status}");
            match (on(was, status), on(now, status)) {
                (Some(one), Some(other)) => answered(answer, one, other, push),
                (Some(_), None) => push(answer, Change::StatusRemoved, false),
                // Each status is one of either's, so it is the other's here.
                _ => push(answer, Change::StatusAdded, true),
            }
        }
    }
    declined(at, was, now, push);
    for query in &was.query {
        let place = format!("{at} ?{}", query.name);
        let found = now.query.iter().find(|other| other.name == query.name);
        if let Some(other) = found
            && other.repeated != query.repeated
        {
            let change = if other.repeated {
                Change::QueryRepeated
            } else {
                Change::QueryOnce
            };
            push(place.clone(), change, query.repeated);
        }
        match found {
            None => push(place, Change::QueryRemoved, false),
            Some(other) if other.required && !query.required => {
                push(place, Change::QueryRequired, true);
            }
            Some(other) if query.required && !other.required => {
                push(place, Change::QueryOptional, false);
            }
            Some(_) => {}
        }
    }
    for query in &now.query {
        if !was.query.iter().any(|other| other.name == query.name) {
            let place = format!("{at} ?{}", query.name);
            push(place, Change::QueryAdded, query.required);
        }
    }
    refusals(at, was, now, push);
}

/// Each change of what `was` declines a request with to what `now` does, one
/// operation at `at`. A client that is answered on a status it does not name
/// takes it as an error, so one that is new or gone breaks none.
fn declined(
    at: &str,
    was: &Operation,
    now: &Operation,
    push: &mut impl FnMut(String, Change, bool),
) {
    for one in &was.declined {
        let place = format!("{at} answer {}", one.status);
        let found = now.declined.iter().find(|it| it.status == one.status);
        match found {
            None => push(place, Change::StatusRemoved, false),
            Some(other) if other.answer != one.answer => {
                push(place, Change::AnswerRetyped, true);
            }
            Some(_) => {}
        }
    }
    for one in &now.declined {
        if !was.declined.iter().any(|it| it.status == one.status) {
            let place = format!("{at} answer {}", one.status);
            push(place, Change::StatusAdded, false);
        }
    }
}

/// Each change of the problems `was` names to those `now` does, one
/// operation at `at`. A client that meets a problem of a code it does not
/// name takes it as any other error, so none breaks it.
fn refusals(
    at: &str,
    was: &Operation,
    now: &Operation,
    push: &mut impl FnMut(String, Change, bool),
) {
    for refusal in &was.refusals {
        let place = format!("{at} !{}", refusal.code);
        match now.refusals.iter().find(|other| other.code == refusal.code) {
            None => push(place, Change::RefusalRemoved, false),
            Some(other) if other.status != refusal.status => {
                push(place, Change::RefusalStatus, false);
            }
            Some(_) => {}
        }
    }
    for refusal in &now.refusals {
        if !was.refusals.iter().any(|other| other.code == refusal.code) {
            let place = format!("{at} !{}", refusal.code);
            push(place, Change::RefusalAdded, false);
        }
    }
}

/// What `operation` answers with on `status`, where it succeeds on it.
fn on(operation: &Operation, status: u16) -> Option<&Success> {
    operation
        .successes
        .iter()
        .find(|success| success.status == status)
}

/// The change at `at` of an answer on one status, from `was` to `now`.
/// A client reads a body in the form it was written for, so one answered
/// in another breaks it.
fn answered(at: String, was: &Success, now: &Success, push: &mut impl FnMut(String, Change, bool)) {
    if was.form != now.form {
        push(at.clone(), Change::FormChanged, true);
    }
    // A caller that was answered a file of one content type reads it as
    // that one; one that took a file of any takes each.
    if let (Form::File(_), Form::File(_)) = (was.form, now.form)
        && was.media != now.media
    {
        push(at.clone(), Change::ContentTypeChanged, was.media.is_some());
    }
    match (was.answer(), now.answer()) {
        (None, Some(_)) => push(at, Change::AnswerAdded, false),
        (Some(_), None) => push(at, Change::AnswerRemoved, true),
        (Some(one), Some(other)) => {
            if was.listed != now.listed {
                push(at.clone(), Change::AnswerListChanged, true);
            }
            if one != other {
                push(at, Change::AnswerRetyped, true);
            }
        }
        (None, None) => {}
    }
}

/// A change of each named type of `model`, as one that is new or gone
/// whole breaks a reader and a writer where it is gone.
fn whole(model: &Model, what: What) -> Vec<(String, (What, bool, bool))> {
    let gone = what == What::Removed;
    model
        .definitions()
        .iter()
        .map(|definition| (definition.name.clone(), (what, gone, gone)))
        .collect()
}

/// The name of every type `contract` reaches from each `named`, through
/// the types each names in turn.
fn reached<'c>(
    contract: &'c Contract,
    named: impl Iterator<Item = &'c String>,
) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let Some(model) = contract.model() else {
        return seen;
    };
    let mut open: Vec<&str> = named.map(String::as_str).collect();
    while let Some(name) = open.pop() {
        if !seen.insert(name.to_owned()) {
            continue;
        }
        if let Some(definition) = model.definition(name) {
            open.extend(names(&definition.shape));
        }
    }
    seen
}

/// A part of a type that names other types.
enum Part<'m> {
    Shape(&'m Shape),
    Fields(&'m Struct),
    Type(&'m Type),
}

/// The name of each type `shape` names, at any depth of it, but within
/// the types it names.
fn names(shape: &Shape) -> Vec<&str> {
    let mut found = Vec::new();
    let mut open = vec![Part::Shape(shape)];
    while let Some(part) = open.pop() {
        match part {
            Part::Shape(Shape::Struct(fields)) => open.push(Part::Fields(fields)),
            Part::Shape(Shape::Tagged(tagged)) => open.extend(
                tagged
                    .variants
                    .iter()
                    .map(|variant| Part::Fields(&variant.fields)),
            ),
            Part::Shape(Shape::Untagged(types)) | Part::Type(Type::Tuple(types)) => {
                open.extend(types.iter().map(Part::Type));
            }
            Part::Shape(Shape::Alias(ty)) => open.push(Part::Type(ty)),
            Part::Fields(fields) => {
                open.extend(fields.fields.iter().map(|field| Part::Type(&field.ty)));
                if let Rest::Typed(rest) = &fields.rest {
                    open.push(Part::Type(rest));
                }
            }
            Part::Type(Type::List(inner) | Type::Map(inner) | Type::Nullable(inner)) => {
                open.push(Part::Type(inner));
            }
            Part::Type(Type::Inline(inline)) => open.push(Part::Shape(inline)),
            Part::Type(Type::Named(name)) => found.push(name.as_str()),
            // A scalar, a closed set, or a part the model may come to hold
            // that names no type this crate knows of.
            Part::Shape(_) | Part::Type(_) => {}
        }
    }
    found
}

#[cfg(test)]
mod tests;
