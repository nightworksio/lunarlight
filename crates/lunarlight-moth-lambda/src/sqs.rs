//! SQS, as a Moth queue on Lambda sends to it and settles what it
//! delivered: through any `Http`, each request signed with Signature
//! Version 4, in SQS's JSON protocol.
//!
//! Every action is a `POST` to the service's root with its name in
//! `X-Amz-Target` and its parameters as a JSON object, as
//! <https://docs.aws.amazon.com/AWSSimpleQueueService/latest/APIReference/>
//! writes each: `SendMessageBatch`, `ChangeMessageVisibility`,
//! `DeleteMessage` and `GetQueueUrl`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use lunarlight_aws::{Credentials, Endpoint, Signer};
use lunarlight_clock::Clock;
use lunarlight_http::{Http, Method, Request, Response};
use lunarlight_json::{New, Options, Step, Value, parse};
use lunarlight_moth_queue::{DeadLetter, Outgoing, QueueName, Sender, SenderError};
use lunarlight_secret::SecretText;

use crate::event::{FIFO, Source};

/// The first label of SQS's host in every region, and the name it signs
/// with.
const SERVICE: &str = "sqs";

/// SQS's identifier, which the variable naming its own endpoint is made
/// from: `AWS_ENDPOINT_URL_SQS`.
pub(crate) const SERVICE_ID: &str = "SQS";

/// The media type of SQS's JSON protocol.
const JSON_1_0: &str = "application/x-amz-json-1.0";

/// The most messages one `SendMessageBatch` takes.
const MOST_IN_A_BATCH: usize = 10;

/// The longest SQS holds a message back before it is first delivered:
/// fifteen minutes.
pub const MOST_DELAY: Duration = Duration::from_mins(15);

/// The longest SQS keeps a message out of sight: twelve hours.
pub const MOST_HIDDEN: Duration = Duration::from_hours(12);

/// The longest a run of a Lambda function takes: fifteen minutes.
const LONGEST_RUN: Duration = Duration::from_mins(15);

/// The longest a message tried again is kept out of sight for: twelve
/// hours, less the longest run. SQS counts its twelve hours from the
/// moment the message was received, and refuses a timeout past what is
/// left of them, so a wait held to this is taken however long the run
/// that received it has taken.
const MOST_WAIT: Duration = MOST_HIDDEN.saturating_sub(LONGEST_RUN);

/// The suffix a queue's dead-letter queue is named with, unless it is told
/// another.
pub const DEAD_LETTERS: &str = "-dead-letters";

/// The errors SQS answers that say it was too busy, which have the status
/// of one that says the request is wrong: the message may pass later.
const TOO_BUSY: [&str; 3] = ["RequestThrottled", "ThrottlingException", "KmsThrottled"];

/// SQS in one region, through `http`, each request signed at `clock`'s
/// time: the [`Sender`] a Moth application sends with on Lambda, and what
/// [`Deliveries`](crate::Deliveries) settles each message it delivered
/// through.
///
/// A Moth queue is the SQS queue of its name, after the prefix it is
/// [`prefixed`](Self::prefixed) with, and with `.fifo` after it where it
/// is [`fifo`](Self::fifo). Its dead letters go to the queue of the same
/// name with [`DEAD_LETTERS`] after it, before any `.fifo`, unless
/// [`dead_letters`](Self::dead_letters) names another suffix: `notes` sets
/// its letters aside in `notes-dead-letters`, and `notes.fifo` in
/// `notes-dead-letters.fifo`, which must be a FIFO queue too.
///
/// A queue's URL is asked of SQS with `GetQueueUrl` the first time a
/// message is sent to it, and kept: nothing needs to know the account.
pub struct Sqs<H, K> {
    endpoint: Endpoint,
    signer: Signer,
    http: H,
    clock: K,
    prefix: String,
    dead: String,
    fifo: BTreeSet<QueueName>,
    urls: Mutex<BTreeMap<String, String>>,
}

/// Where it is and how it names queues; never the credentials it signs
/// with, nor its client.
impl<H, K> fmt::Debug for Sqs<H, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sqs")
            .field("endpoint", &self.endpoint.url())
            .field("region", &self.signer.region())
            .field("prefix", &self.prefix)
            .field("dead", &self.dead)
            .field("fifo", &self.fifo)
            .finish_non_exhaustive()
    }
}

/// A prefix or a suffix of a queue's name that holds a byte SQS does not
/// take in one: anything but ASCII letters, digits, `-` and `_`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unnamable {
    /// The byte's place in what was given, counted from 0.
    at: usize,
}

impl Unnamable {
    /// The place of the byte, counted from 0.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The kind of the error, `unnamable`, the one a caller matches.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unnamable"
    }
}

impl fmt::Display for Unnamable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "an SQS queue's name may not hold the byte at {}",
            self.at
        )
    }
}

impl std::error::Error for Unnamable {}

/// `part` of a queue's name, where SQS takes every byte of it.
fn nameable(part: &str) -> Result<String, Unnamable> {
    let takes = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
    match part.bytes().position(|byte| !takes(byte)) {
        Some(at) => Err(Unnamable { at }),
        None => Ok(part.to_owned()),
    }
}

/// `wait` in whole seconds, rounded up, so that nothing is let through
/// before its time.
fn seconds(wait: Duration) -> u64 {
    wait.as_secs()
        .saturating_add(u64::from(wait.subsec_nanos() > 0))
}

/// A message on its way to SQS: its body, the seconds it is held back, and
/// the Moth id it is sent under.
struct Put<'a> {
    body: String,
    delay: u64,
    id: &'a str,
}

impl<H: Http, K: Clock> Sqs<H, K> {
    /// SQS in `region`, at `endpoint` where one is given and otherwise at
    /// the region's own, reached through `http` and signed with
    /// `credentials` at `clock`'s time.
    ///
    /// # Errors
    ///
    /// [`lunarlight_aws::Error`] where the region is not named as AWS
    /// names one, or the endpoint is no base URL of a host.
    pub fn new(
        region: &str,
        endpoint: Option<&str>,
        credentials: Credentials,
        http: H,
        clock: K,
    ) -> Result<Self, lunarlight_aws::Error> {
        Ok(Self {
            endpoint: Endpoint::resolved(SERVICE, region, endpoint)?,
            signer: Signer::new(credentials, region, SERVICE)?,
            http,
            clock,
            prefix: String::new(),
            dead: DEAD_LETTERS.to_owned(),
            fifo: BTreeSet::new(),
            urls: Mutex::new(BTreeMap::new()),
        })
    }

    /// The same, each Moth queue the SQS queue of its name after `prefix`:
    /// what keeps the queues of several applications in one account apart.
    ///
    /// # Errors
    ///
    /// [`Unnamable`] where `prefix` holds a byte SQS does not take in a
    /// name.
    pub fn prefixed(mut self, prefix: &str) -> Result<Self, Unnamable> {
        self.prefix = nameable(prefix)?;
        Ok(self)
    }

    /// The same, each queue's dead letters sent to the queue of its name
    /// with `suffix` after it, before any `.fifo`.
    ///
    /// # Errors
    ///
    /// [`Unnamable`] where `suffix` is empty, as a queue would then set its
    /// letters aside in itself, or holds a byte SQS does not take in a
    /// name.
    pub fn dead_letters(mut self, suffix: &str) -> Result<Self, Unnamable> {
        if suffix.is_empty() {
            return Err(Unnamable { at: 0 });
        }
        self.dead = nameable(suffix)?;
        Ok(self)
    }

    /// The same, with `queue` a FIFO queue in SQS, named with `.fifo`.
    ///
    /// A FIFO queue keeps one of two messages sent under one id within
    /// five minutes, which is why a Moth queue is made one: each message
    /// is sent with its id as its deduplication id. Moth's queues keep no
    /// order, so each message is a group of its own, and one that waits
    /// holds no other back. A FIFO queue holds back no single message, so
    /// a message sent to one with a delay is refused.
    #[must_use]
    pub fn fifo(mut self, queue: QueueName) -> Self {
        self.fifo.insert(queue);
        self
    }

    /// The name in SQS of the Moth queue `queue`.
    #[must_use]
    pub fn name(&self, queue: &QueueName) -> String {
        let fifo = if self.fifo.contains(queue) { FIFO } else { "" };
        format!("{}{queue}{fifo}", self.prefix)
    }

    /// The Moth queue that the SQS queue `source` is, where its name is one
    /// after the prefix.
    pub(crate) fn queue_of(&self, source: &Source) -> Option<QueueName> {
        let name = source.stem().strip_prefix(self.prefix.as_str())?;
        QueueName::new(name).ok()
    }

    /// The URL of the SQS queue `source`, at this endpoint.
    pub(crate) fn url_of(&self, source: &Source) -> String {
        self.endpoint
            .at(&format!("/{}/{}", source.account, source.name))
    }

    /// The URL of the dead-letter queue of the SQS queue `source`.
    fn dead_url_of(&self, source: &Source) -> String {
        let fifo = if source.fifo() { FIFO } else { "" };
        let name = format!("{}{}{fifo}", source.stem(), self.dead);
        self.endpoint.at(&format!("/{}/{name}", source.account))
    }

    /// Keeps the message received as `receipt` from the queue at `url` out
    /// of sight for `after`, rounded up to a whole second and held to
    /// eleven hours and three quarters, [`MOST_HIDDEN`] less the fifteen
    /// minutes a run takes at most, which SQS takes whenever in the run it
    /// is asked: the message is delivered again once it is over.
    ///
    /// # Errors
    ///
    /// [`SenderError`] where SQS could not be reached or refused it.
    pub(crate) async fn hide(
        &self,
        url: &str,
        receipt: &str,
        after: Duration,
    ) -> Result<(), SenderError> {
        let hidden = seconds(after.min(MOST_WAIT)).to_string();
        let asked = New::Object(vec![
            ("QueueUrl", New::String(url)),
            ("ReceiptHandle", New::String(receipt)),
            ("VisibilityTimeout", New::Number(&hidden)),
        ]);
        self.call("ChangeMessageVisibility", asked.compact())
            .await
            .map(drop)
    }

    /// Deletes the message received as `receipt` from the queue at `url`.
    ///
    /// # Errors
    ///
    /// [`SenderError`] where SQS could not be reached or refused it.
    pub(crate) async fn delete(&self, url: &str, receipt: &str) -> Result<(), SenderError> {
        let asked = New::Object(vec![
            ("QueueUrl", New::String(url)),
            ("ReceiptHandle", New::String(receipt)),
        ]);
        self.call("DeleteMessage", asked.compact()).await.map(drop)
    }

    /// Sends `letter`, a message of the SQS queue `source` set aside, to
    /// that queue's dead-letter queue, as
    /// [`DeadLetter::envelope`] writes it.
    ///
    /// # Errors
    ///
    /// [`SenderError`] where SQS could not be reached or refused it.
    pub(crate) async fn set_aside(
        &self,
        source: &Source,
        letter: &DeadLetter,
    ) -> Result<(), SenderError> {
        let put = Put {
            body: letter.envelope(),
            delay: 0,
            id: letter.id().as_str(),
        };
        self.put(&self.dead_url_of(source), source.fifo(), &[put])
            .await
    }

    /// The URL of the SQS queue `name`, asked of SQS the first time and
    /// kept.
    async fn url(&self, name: &str) -> Result<String, SenderError> {
        if let Some(url) = self.known(name) {
            return Ok(url);
        }
        let asked = New::Object(vec![("QueueName", New::String(name))]).compact();
        let answer = self.call("GetQueueUrl", asked).await?;
        let document = parse(&answer, &Options::new())
            .map_err(|_| SenderError::unavailable("SQS's answer is not JSON"))?;
        let url = document
            .root()
            .get(Step::Key("QueueUrl"))
            .and_then(|url| url.as_str())
            .ok_or_else(|| SenderError::unavailable("SQS answered no URL of the queue"))?
            .to_owned();
        // A URL is put in whole or not at all, so a lock some thread
        // panicked holding still guards a map that is whole.
        let mut urls = self.urls.lock().unwrap_or_else(PoisonError::into_inner);
        urls.insert(name.to_owned(), url.clone());
        Ok(url)
    }

    /// The URL of the SQS queue `name`, where it was asked for before.
    fn known(&self, name: &str) -> Option<String> {
        let urls = self.urls.lock().unwrap_or_else(PoisonError::into_inner);
        urls.get(name).cloned()
    }

    /// Sends `puts` to the queue at `url`, a FIFO one where `fifo` says
    /// so, in batches of [`MOST_IN_A_BATCH`], until one fails.
    ///
    /// # Errors
    ///
    /// [`SenderError`] where SQS could not be reached, refused a batch, or
    /// did not take each of its messages: refused where SQS says the fault
    /// is the sender's, and unavailable where it is SQS's own.
    async fn put(&self, url: &str, fifo: bool, puts: &[Put<'_>]) -> Result<(), SenderError> {
        for batch in puts.chunks(MOST_IN_A_BATCH) {
            let answer = self
                .call("SendMessageBatch", batched(url, fifo, batch))
                .await?;
            let document = parse(&answer, &Options::new())
                .map_err(|_| SenderError::unavailable("SQS's answer is not JSON"))?;
            let failed = document.root().get(Step::Key("Failed"));
            let first = match failed.map(|failed| failed.value()) {
                Some(Value::Array(failed)) => failed.items().next(),
                _ => None,
            };
            if let Some(first) = first {
                let code = first.get(Step::Key("Code")).and_then(|code| code.as_str());
                let said = format!(
                    "SQS did not take a message: {}",
                    code.unwrap_or("it gave no code")
                );
                let senders = first
                    .get(Step::Key("SenderFault"))
                    .map(|fault| fault.value());
                return Err(if senders == Some(Value::Bool(true)) {
                    SenderError::refused(said)
                } else {
                    SenderError::unavailable(said)
                });
            }
        }
        Ok(())
    }

    /// What SQS answers to `action` with the parameters `asked`: the text
    /// of its answer.
    ///
    /// # Errors
    ///
    /// [`SenderError`] where the request could not be signed or sent, or SQS
    /// answered with an error, told by its name alone.
    async fn call(&self, action: &str, asked: String) -> Result<String, SenderError> {
        // A message is the application's, so its body is in no log of
        // requests.
        let request = Request::new(Method::Post, SecretText::plain(self.endpoint.at("/")))
            .header("Content-Type", SecretText::plain(JSON_1_0))
            .header(
                "X-Amz-Target",
                SecretText::plain(format!("AmazonSQS.{action}")),
            )
            .sealed_body(asked);
        let signed = self.signer.sign(request, self.clock.now());
        let response = match self.http.send(signed.map_err(SenderError::refused)?).await {
            Ok(response) => response,
            // Neither a request the policy refused nor one no client sends
            // is sent again by trying later.
            Err(error) if error.unanswered().refused_before_sending() => {
                return Err(SenderError::refused(error));
            }
            Err(error) => return Err(SenderError::unavailable(error)),
        };
        if !response.succeeded() {
            return Err(refusal(&response));
        }
        String::from_utf8(response.body.unwrap_or_default())
            .map_err(|_| SenderError::unavailable("SQS's answer is not text"))
    }
}

/// The parameters of a `SendMessageBatch` of `puts` to the queue at `url`:
/// each entry numbered by its place, and to a FIFO queue sent under its
/// Moth id as its deduplication id and its group, to any other with its
/// delay.
fn batched(url: &str, fifo: bool, puts: &[Put<'_>]) -> String {
    let numbers: Vec<String> = (0..puts.len()).map(|at| at.to_string()).collect();
    let delays: Vec<String> = puts.iter().map(|put| put.delay.to_string()).collect();
    let entries = puts
        .iter()
        .zip(&numbers)
        .zip(&delays)
        .map(|((put, number), delay)| {
            let mut entry = vec![
                ("Id", New::String(number)),
                ("MessageBody", New::String(&put.body)),
            ];
            if fifo {
                entry.push(("MessageDeduplicationId", New::String(put.id)));
                entry.push(("MessageGroupId", New::String(put.id)));
            } else {
                entry.push(("DelaySeconds", New::Number(delay)));
            }
            New::Object(entry)
        })
        .collect();
    New::Object(vec![
        ("QueueUrl", New::String(url)),
        ("Entries", New::Array(entries)),
    ])
    .compact()
}

/// Why SQS answered `response`, an error, told by its status and the name
/// of its error alone: its message may quote the request.
fn refusal(response: &Response) -> SenderError {
    let body = response.body.as_deref().unwrap_or_default();
    let named = std::str::from_utf8(body).ok().and_then(|body| {
        let document = parse(body, &Options::new()).ok()?;
        let kind = document
            .root()
            .get(Step::Key("__type"))?
            .as_str()?
            .to_owned();
        // `com.amazonaws.sqs#QueueDoesNotExist`
        let name = kind.rsplit('#').next().unwrap_or_default().to_owned();
        let shown = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'.';
        (!name.is_empty() && name.len() <= 128 && name.bytes().all(shown)).then_some(name)
    });
    let status = response.status;
    let said = match &named {
        Some(name) => format!("SQS answered {status} {name}"),
        None => format!("SQS answered {status}"),
    };
    let busy = named
        .as_deref()
        .is_some_and(|name| TOO_BUSY.contains(&name));
    if busy || status >= 500 {
        SenderError::unavailable(said)
    } else {
        SenderError::refused(said)
    }
}

impl<H: Http, K: Clock> Sender for Sqs<H, K> {
    /// Sends `messages` to the SQS queue of `queue`'s name, in batches of
    /// ten, each under its id: to a FIFO queue as its deduplication id and
    /// its group, and to any other with its delay in whole seconds,
    /// rounded up.
    ///
    /// A message held back longer than SQS holds one, fifteen minutes, or
    /// held back at all on a FIFO queue, is refused before anything is
    /// sent, rather than delivered early.
    async fn send(&self, queue: &QueueName, messages: Vec<Outgoing>) -> Result<(), SenderError> {
        let fifo = self.fifo.contains(queue);
        let mut puts = Vec::with_capacity(messages.len());
        for outgoing in &messages {
            let delay = outgoing.delay();
            if fifo && !delay.is_zero() {
                return Err(SenderError::refused(
                    "a FIFO queue of SQS holds back no single message",
                ));
            }
            if delay > MOST_DELAY {
                return Err(SenderError::refused(
                    "SQS holds a message back fifteen minutes at most",
                ));
            }
            puts.push(Put {
                body: outgoing.envelope(),
                delay: seconds(delay),
                id: outgoing.id().as_str(),
            });
        }
        if puts.is_empty() {
            return Ok(());
        }
        let url = self.url(&self.name(queue)).await?;
        self.put(&url, fifo, &puts).await
    }
}

#[cfg(test)]
mod tests;
