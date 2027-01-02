//! The events that are no HTTP request, as Lambda hands them over: a batch
//! of SQS's messages, and the event an `EventBridge` rule, or a schedule
//! of `EventBridge` Scheduler, sends when it is due.
//!
//! Each is read into values that borrow nothing from the event, so a
//! handler that waits holds no document. The shapes are the ones Lambda's
//! documentation writes: <https://docs.aws.amazon.com/lambda/latest/dg/with-sqs.html>
//! and <https://docs.aws.amazon.com/eventbridge/latest/userguide/eb-run-lambda-schedule.html>.
//! Scheduler sends the same shape, of a source and with an ARN of its own.

use std::time::SystemTime;

use jiff::Timestamp;
use lunarlight_aws_lambda::MOST_EVENT_BYTES;
use lunarlight_json::{Kind, Node, Options, Step, Value, parse_unique};

/// What an event that is no HTTP request is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// A batch of SQS's messages, from one queue.
    Sqs(Vec<Record>),
    /// The scheduled event of an `EventBridge` rule or of a schedule of
    /// Scheduler's.
    Scheduled(Scheduled),
    /// Anything else: another service's event, or an application's own.
    Other,
    /// An event of one of the kinds above that cannot be read as one, for
    /// this reason.
    Unreadable(&'static str),
}

/// One of SQS's messages, as Lambda hands it over.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Record {
    /// SQS's id of the message, which a batch item failure names it by.
    pub(crate) message_id: String,
    /// What the message is changed and deleted through, for this receipt.
    pub(crate) receipt: String,
    /// The message's body: the event a Moth queue writes.
    pub(crate) body: String,
    /// The number of this try, the first being 1: SQS's
    /// `ApproximateReceiveCount`.
    pub(crate) attempt: u32,
    /// The queue it came from.
    pub(crate) source: Source,
    /// The group of a FIFO queue it was sent in, SQS's `MessageGroupId`:
    /// what its order is kept within.
    pub(crate) group: Option<String>,
}

/// The body is the application's, so it is shown by its length alone, and
/// the receipt handle, which changes and deletes the message, not at all.
impl std::fmt::Debug for Record {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Record")
            .field("message_id", &self.message_id)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .field("attempt", &self.attempt)
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

/// A queue, as the ARN an SQS event names it by says:
/// `arn:<partition>:sqs:<region>:<account>:<name>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Source {
    /// The account the queue is in, in digits.
    pub(crate) account: String,
    /// The queue's name in SQS, `.fifo` included where it is one.
    pub(crate) name: String,
}

impl Source {
    /// The queue `arn` names, where it is the ARN of an SQS queue whose
    /// account is digits and whose name holds only what SQS lets a name
    /// hold, so that neither leads a URL made of them anywhere else.
    pub(crate) fn read(arn: &str) -> Option<Self> {
        let mut parts = arn.split(':');
        let read = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        );
        let (Some("arn"), Some(_), Some("sqs"), Some(_), Some(account), Some(name), None) = read
        else {
            return None;
        };
        let digits = !account.is_empty() && account.bytes().all(|byte| byte.is_ascii_digit());
        let named = !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte));
        (digits && named).then(|| Self {
            account: account.to_owned(),
            name: name.to_owned(),
        })
    }

    /// Whether it is a FIFO queue, which SQS names with `.fifo` at the end.
    pub(crate) fn fifo(&self) -> bool {
        self.name.ends_with(FIFO)
    }

    /// Its name without `.fifo`.
    pub(crate) fn stem(&self) -> &str {
        self.name.strip_suffix(FIFO).unwrap_or(&self.name)
    }
}

/// What SQS names a FIFO queue with at the end.
pub(crate) const FIFO: &str = ".fifo";

/// A scheduled event: the rule or the schedule that sent it and the instant
/// it fired at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scheduled {
    /// The name of the rule or the schedule, the last part of its ARN.
    pub(crate) rule: String,
    /// The instant it fired at, the event's `time`.
    pub(crate) due: SystemTime,
}

/// What `event` is, where it is no HTTP request.
///
/// A batch of SQS's messages is an object whose `Records` are each of the
/// `eventSource` `aws:sqs`; a scheduled event one whose `detail-type` is
/// `Scheduled Event` and whose `source` is `aws.events`, a rule's, or
/// `aws.scheduler`, a schedule's of Scheduler. Anything else is
/// [`Event::Other`]. An event that is no JSON, nests too deep or names a
/// member twice is unreadable, as `lunarlight-aws` reads a request: a member
/// named twice is read as the first by some readers and the last by others.
pub(crate) fn read(event: &[u8]) -> Event {
    let Ok(text) = std::str::from_utf8(event) else {
        return Event::Unreadable("the event is not UTF-8");
    };
    let limits = lunarlight_json::Limits::default().bytes(MOST_EVENT_BYTES);
    let document = match parse_unique(text, &Options::new().limits(limits)) {
        Ok(document) => document,
        Err(error) if matches!(error.reason(), Kind::Repeated) => {
            return Event::Unreadable("the event names a member twice");
        }
        Err(_) => return Event::Unreadable("the event is not JSON"),
    };
    let root = document.root();
    if let Some(batch) = batch(&root) {
        let records: Option<Vec<Record>> = batch.iter().map(record).collect();
        return records.map_or(
            Event::Unreadable("a message of the batch is not as SQS writes one"),
            Event::Sqs,
        );
    }
    let said = |name: &str| root.get(Step::Key(name)).and_then(|node| node.as_str());
    let sender = match said("source") {
        Some("aws.events") => Some(":rule/"),
        Some("aws.scheduler") => Some(":schedule/"),
        _ => None,
    };
    if let Some(sender) = sender
        && said("detail-type") == Some("Scheduled Event")
    {
        return scheduled(&root, sender).map_or(
            Event::Unreadable(
                "the scheduled event names no rule or schedule, or no time it fired at",
            ),
            Event::Scheduled,
        );
    }
    Event::Other
}

/// The messages of `root`, where it is a batch of SQS's: an array of
/// `Records` that is not empty, each from SQS.
fn batch<'a>(root: &Node<'a>) -> Option<Vec<Node<'a>>> {
    let Some(Value::Array(records)) = root.get(Step::Key("Records")).map(|node| node.value())
    else {
        return None;
    };
    let from_sqs = |record: &Node<'a>| {
        record
            .get(Step::Key("eventSource"))
            .and_then(|source| source.as_str())
            == Some("aws:sqs")
    };
    let records: Vec<Node<'a>> = records.items().collect();
    (!records.is_empty() && records.iter().all(from_sqs)).then_some(records)
}

/// The message `node` holds, where each part of it is as SQS writes it.
fn record(node: &Node<'_>) -> Option<Record> {
    let text = |name: &str| node.get(Step::Key(name)).and_then(|found| found.as_str());
    let attribute = |name: &str| {
        node.get(Step::Key("attributes"))
            .and_then(|attributes| attributes.get(Step::Key(name)))
    };
    let attempt = match attribute("ApproximateReceiveCount") {
        None => 1,
        Some(count) => count.as_str()?.parse().ok()?,
    };
    let group = match attribute("MessageGroupId") {
        None => None,
        Some(group) => Some(group.as_str()?.to_owned()),
    };
    Some(Record {
        message_id: text("messageId")?.to_owned(),
        receipt: text("receiptHandle")?.to_owned(),
        body: text("body")?.to_owned(),
        attempt,
        source: Source::read(text("eventSourceARN")?)?,
        group,
    })
}

/// The scheduled event `root` holds: the name of its first resource, whose
/// ARN holds `sender`, the kind of it, after the last `/`, as a rule on
/// another bus than the default names its bus before it, and a schedule its
/// group; and its `time`, as RFC 3339 writes an instant, where the system's
/// clock holds it.
fn scheduled(root: &Node<'_>, sender: &str) -> Option<Scheduled> {
    let arn = root
        .get(Step::Key("resources"))?
        .get(Step::Index(0))?
        .as_str()?;
    let rule = arn.strip_prefix("arn:")?.rsplit_once(sender)?.1;
    let rule = rule.rsplit('/').next().filter(|rule| !rule.is_empty())?;
    let time = root.get(Step::Key("time"))?.as_str()?;
    let due: Timestamp = time.parse().ok()?;
    Some(Scheduled {
        rule: rule.to_owned(),
        due: SystemTime::try_from(due).ok()?,
    })
}

#[cfg(test)]
mod tests;
