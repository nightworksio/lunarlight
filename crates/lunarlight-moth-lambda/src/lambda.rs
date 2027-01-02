//! An application as a Lambda function: its routes for each HTTP request,
//! its queues for each batch of SQS's messages, and its jobs for each
//! scheduled event of a rule or of a schedule of `EventBridge` Scheduler.

use std::fmt;
use std::sync::Arc;

use lunarlight_aws::lambda::RequestPayload;
use lunarlight_aws_lambda::{Context, DynFunction, Failure, Function, Invocation, Serve, Served};
use lunarlight_clock::{Clock, SystemClock};
use lunarlight_http::{Http, Response};
use lunarlight_moth::handover::{Received, Target, TrustedHeaders};
use lunarlight_moth::{App, JobError, Runs, StartError, Unserved, Wake};
use lunarlight_rand::SystemRandom;
use lunarlight_secret::SecretText;

use crate::deliveries::{Deliveries, Delivering};
use crate::event::{self, Event, Scheduled};
use crate::handed::{Waited, Whole};

/// The most bytes of a rule's name, as `EventBridge` takes one.
pub const MOST_RULE_BYTES: usize = 64;

/// The kind of the failure of a rule's invocation whose job failed.
pub const JOB_FAILED: &str = "Moth.JobFailed";

/// The kind of the failure of a rule's invocation that names no job of the
/// application.
pub const UNKNOWN_JOB: &str = "Moth.UnknownJob";

/// An application, and what it does with each event that is no HTTP
/// request: the function a [`serve`](crate::serve) runs.
///
/// An HTTP request a function URL or an API Gateway HTTP API hands over in
/// payload 2.0 is answered by the application's routes, through
/// [`Answering`]. A batch of SQS's messages goes to its
/// [`Deliveries`], and the scheduled event of an `EventBridge` rule, or of a
/// schedule of `EventBridge` Scheduler, fires the application's job of its
/// name, through [`Events`]. Any other
/// event goes to the function [`otherwise`](Self::otherwise) names, and fails
/// as `Runtime.UnhandledEvent` where it names none.
///
/// A job is started by the rule of its name, after a prefix where the
/// function is given one: the rule is what fires it, and the schedule the
/// application gives the job is what the rule's own is written from when
/// it is deployed. So every job's name, after the prefix, is one a rule
/// may have, and a schedule too, whose names are held to the same.
pub struct Lambda<C> {
    app: App<C>,
    deliveries: Option<Box<dyn Delivering>>,
    otherwise: Option<Box<dyn DynFunction + Send>>,
    prefix: String,
}

/// What it answers, never its context, which is the application's to
/// show.
impl<C> fmt::Debug for Lambda<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lambda")
            .field("app", &self.app)
            .field("deliveries", &self.deliveries.is_some())
            .field("otherwise", &self.otherwise.is_some())
            .field("prefix", &self.prefix)
            .finish()
    }
}

/// Why an application's jobs cannot each be started by an `EventBridge`
/// rule: a rule's name is 1 to [`MOST_RULE_BYTES`] ASCII letters, digits,
/// `.`, `-` and `_`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RuleError {
    /// The prefix holds a byte a rule's name may not.
    Prefix(String),
    /// The job of this name, after the prefix, is no name a rule may have.
    Job(String),
}

impl RuleError {
    /// The kind of the error, in `snake_case`: `prefix` or `job`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Prefix(_) => "prefix",
            Self::Job(_) => "job",
        }
    }
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prefix(prefix) => {
                write!(f, "the prefix `{prefix}` holds a byte no rule's name may")
            }
            Self::Job(name) => write!(
                f,
                "the job `{name}` cannot be started by a rule: a rule's name is 1 to \
                 {MOST_RULE_BYTES} ASCII letters, digits, `.`, `-` and `_`, the prefix among them"
            ),
        }
    }
}

impl std::error::Error for RuleError {}

/// Whether `rule` is a name `EventBridge` takes for a rule.
fn is_rule(rule: &str) -> bool {
    let takes = |byte: u8| byte.is_ascii_alphanumeric() || b".-_".contains(&byte);
    (1..=MOST_RULE_BYTES).contains(&rule.len()) && rule.bytes().all(takes)
}

impl<C: Send + Sync + 'static> Lambda<C> {
    /// The function of `app`, each of its jobs started by the rule of its
    /// name, and which takes no SQS message until it is given its
    /// deliveries. Each request's id, and each page's nonce, is drawn from
    /// the system's random bytes.
    ///
    /// # Errors
    ///
    /// [`RuleError::Job`] where a job's name is no name a rule may have.
    pub fn new(app: App<C>) -> Result<Self, RuleError> {
        Self {
            app: app.random(SystemRandom),
            deliveries: None,
            otherwise: None,
            prefix: String::new(),
        }
        .ruled()
    }

    /// The same, each job started by the rule of its name after `prefix`:
    /// what keeps the rules of several applications in one account apart.
    ///
    /// # Errors
    ///
    /// [`RuleError::Prefix`] where `prefix` holds a byte a rule's name may
    /// not, and [`RuleError::Job`] where it makes a job's rule's name
    /// longer than one may be.
    pub fn rules(mut self, prefix: &str) -> Result<Self, RuleError> {
        if !prefix.is_empty() && !is_rule(prefix) {
            return Err(RuleError::Prefix(prefix.to_owned()));
        }
        prefix.clone_into(&mut self.prefix);
        self.ruled()
    }

    /// The same, where each job's rule's name is one a rule may have.
    fn ruled(self) -> Result<Self, RuleError> {
        let unruled = self
            .named()
            .find(|name| !is_rule(&format!("{}{name}", self.prefix)));
        match unruled {
            Some(name) => Err(RuleError::Job(name.to_owned())),
            None => Ok(self),
        }
    }

    /// The names of the application's jobs: those of a schedule in the order
    /// they were added, and then those of a moment.
    fn named(&self) -> impl Iterator<Item = &str> {
        let scheduled = self.app.jobs().map(|(name, _)| name);
        scheduled.chain(self.app.moments())
    }

    /// The name of the rule that starts each of the application's jobs,
    /// those of a schedule in the order they were added and then those of a
    /// moment: what a deployment names its rules. The rule of a job of a
    /// moment fires as often as the job is to be looked at, every minute say.
    pub fn rule_names(&self) -> impl Iterator<Item = String> + '_ {
        self.named().map(|name| format!("{}{name}", self.prefix))
    }

    /// The same, with the batches of SQS's messages handed to
    /// `deliveries`.
    #[must_use]
    pub fn deliveries<H, K>(mut self, deliveries: Deliveries<H, K>) -> Self
    where
        H: Http + Send + 'static,
        K: Clock + Send + 'static,
    {
        self.deliveries = Some(Box::new(deliveries));
        self
    }

    /// The same, every event that is none of Lambda's own this function knows,
    /// an event of the program's, handed to `otherwise`: what a function that
    /// invokes itself, or is invoked by another, does with what it is sent. It is
    /// handed the event as it came, to the byte.
    ///
    /// It answers the invocation with the text of a JSON document, or the
    /// failure Lambda hands over in its place, as every
    /// [`Function`] does. The work the application does
    /// once it has answered is done after it as after a request, so what
    /// `otherwise` leaves through a [`Leave`](lunarlight_moth::Leave) made for
    /// the application, [`App::leaving`](lunarlight_moth::App::leaving), runs
    /// once its answer is sent. A panic of it ends the process, as a job's
    /// does.
    ///
    /// Whoever may invoke the function may send it any event, a request of
    /// its routes and a rule's among them, so an invocation is let in by the
    /// function's policy and not by what the event says. A client of a
    /// function URL or an API sends none: what it sends is the body of a
    /// request.
    ///
    /// ```
    /// use lunarlight_aws_lambda::{Failure, Function, Invocation};
    /// use lunarlight_moth::App;
    /// use lunarlight_moth_lambda::Lambda;
    /// use lunarlight_secret::SecretText;
    ///
    /// /// What the function does with the work it hands itself.
    /// struct Own;
    ///
    /// impl Function for Own {
    ///     async fn invoked(&self, invocation: Invocation) -> Result<SecretText, Failure> {
    ///         let said = format!("{{\"bytes\":{}}}", invocation.event().len());
    ///         Ok(SecretText::plain(said))
    ///     }
    /// }
    ///
    /// let lambda = Lambda::new(App::new(()))?.otherwise(Own);
    /// # Ok::<(), lunarlight_moth_lambda::RuleError>(())
    /// ```
    #[must_use]
    pub fn otherwise(mut self, otherwise: impl Function + Send + 'static) -> Self {
        self.otherwise = Some(Box::new(otherwise));
        self
    }

    /// The same, the application's start steps run: what is awaited once,
    /// before the first invocation is taken, as
    /// [`App::start`](lunarlight_moth::App::start) says.
    ///
    /// The function runs the application's jobs, and the consumers of its
    /// [`Deliveries`] alone: consumers the application keeps are taken out
    /// of it and handed to its deliveries, with `moth-queue`'s
    /// `AppQueues::take_queues`.
    ///
    /// # Errors
    ///
    /// [`StartError`] where a step failed, or the application keeps what the
    /// function does not run, its own consumers or workflows.
    pub async fn start(self) -> Result<Self, StartError> {
        let Self {
            app,
            deliveries,
            otherwise,
            prefix,
        } = self;
        Ok(Self {
            app: app
                .clock(SystemClock)
                .start(Runs::nothing().jobs().afterwards())
                .await?,
            deliveries,
            otherwise,
            prefix,
        })
    }

    /// The function `lunarlight-aws-lambda`'s runtime runs: each HTTP
    /// request read and written as payload 2.0 by its [`Served`], and
    /// every other event handed to its [`Events`]. The two share the one
    /// application.
    #[must_use]
    pub fn function(self) -> Served<Answering<C>, Events<C>> {
        self.shared().0
    }

    /// The function, and the application it shares, which [`serve`]
    /// asks between two invocations for the work it does once it has
    /// answered.
    ///
    /// [`serve`]: crate::serve
    pub(crate) fn shared(self) -> Shared<C> {
        let app = Arc::new(self.app);
        let events = Events {
            app: Arc::clone(&app),
            deliveries: self.deliveries,
            otherwise: self.otherwise,
            prefix: self.prefix,
        };
        let answering = Answering {
            app: Arc::clone(&app),
        };
        (Served::new(answering).otherwise(events), app)
    }
}

/// A function, and the application it shares.
pub(crate) type Shared<C> = (Served<Answering<C>, Events<C>>, Arc<App<C>>);

/// An application as what answers each HTTP request Lambda hands over:
/// the request turned into an `http` crate `Request`, handed over with
/// [`App::answer_from`](lunarlight_moth::App::answer_from) on the function's
/// timer, and its response back.
pub struct Answering<C> {
    app: Arc<App<C>>,
}

impl<C> fmt::Debug for Answering<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answering").field("app", &self.app).finish()
    }
}

impl<C: Send + Sync + 'static> Serve for Answering<C> {
    /// The application's answer to `request`.
    ///
    /// The request is the one the client sent: its method, its path and its
    /// query as they were written, its headers, the cookies among them,
    /// and its body. One the `http` crate cannot hold, a method or a path
    /// it does not take or a header that is none, is answered `400` with
    /// no body before the application sees it, as every host answers a
    /// request it cannot hand over (`Unserved::Unread`).
    ///
    /// A job the answer wakes is not run, and the application logs so: Lambda
    /// freezes the function once it has answered.
    async fn serve(&self, request: RequestPayload, _: Context) -> Response {
        match incoming(&request) {
            Some(incoming) => {
                let (head, body) = incoming.into_parts();
                let handed = self.app.answer_from(head, Whole(body), Waited, None);
                let mut response = handed.await.response;
                if let Some(wake) = Wake::taken(&mut response) {
                    self.app.unwoken(&wake);
                }
                Response::from(response)
            }
            None => Response::from(Unserved::Unread.response()),
        }
    }
}

/// `request` as the `http` crate holds one: its method, a target of its
/// path and its query, its headers in their order, each value that is a
/// secret marked sensitive, its body, and the client at the address Lambda
/// says it came from, for the application's rate limits.
/// Nothing where the `http` crate takes no part of it.
///
/// That address is of Lambda's event and no header's, so no header's word is
/// taken.
fn incoming(request: &RequestPayload) -> Option<http::Request<Vec<u8>>> {
    let path = match request.query() {
        Some(query) => format!("{}?{query}", request.path()),
        None => request.path().to_owned(),
    };
    let target = Target::Parts {
        scheme: None,
        authority: None,
        path_and_query: Some(path),
    };
    let mut received = Received::of(request.method(), target);
    for (name, value) in request.headers() {
        let text = value.expose();
        received = if value.holds_secret() {
            received.secret_field(name, text.as_bytes())
        } else {
            received.field(name, text.as_bytes())
        };
    }
    if let Some(address) = request.source_ip() {
        received = received.client_at(address);
    }
    let head = received.head(&TrustedHeaders::none()).ok()?;
    Some(http::Request::from_parts(head, request.body().to_vec()))
}

/// What a function does with each event that is no HTTP request: a batch
/// of SQS's messages handed to its [`Deliveries`], an `EventBridge` rule's
/// scheduled event to the application's job of the rule's name.
///
/// A batch is answered with Lambda's partial batch response, as
/// [`Deliveries`] says, and a job that did its work with `{}`. The job is
/// handed the instant the rule fired at, the event's `time`, as the
/// instant it was due at. A job that fails fails its invocation as
/// [`JOB_FAILED`], with the job's name alone, and Lambda tries a scheduled
/// event's invocation again twice, as it does each it was not waited for;
/// the job's own error is in the application's log. A rule that names no
/// job fails as [`UNKNOWN_JOB`].
///
/// Any other event goes to the function [`Lambda::otherwise`] names. One where
/// it names none, and a batch where there are no deliveries, fails as
/// [`Failure::UNHANDLED_EVENT`]; one of these that cannot be read as such,
/// as [`Failure::UNREADABLE_EVENT`].
pub struct Events<C> {
    app: Arc<App<C>>,
    deliveries: Option<Box<dyn Delivering>>,
    otherwise: Option<Box<dyn DynFunction + Send>>,
    prefix: String,
}

/// Whether it takes SQS's messages and the program's own events, and its rules' prefix.
impl<C> fmt::Debug for Events<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Events")
            .field("deliveries", &self.deliveries.is_some())
            .field("otherwise", &self.otherwise.is_some())
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl<C: Send + Sync + 'static> Events<C> {
    /// The answer to `scheduled`: the job of its rule run for the instant
    /// it fired at, and `{}` where it did its work.
    ///
    /// The rule of a job of a moment is a look: the job runs for the moment
    /// the application names where that has come by the instant the rule
    /// fired at, and not at all otherwise, which is `{}` too.
    ///
    /// A job it wakes is not run, and the application logs so.
    async fn fire(&self, scheduled: Scheduled) -> Result<SecretText, Failure> {
        let unknown = || {
            let said = format!(
                "no job of the function is started by the rule or the schedule {}",
                scheduled.rule
            );
            Failure::new(UNKNOWN_JOB, said)
        };
        let Some(name) = scheduled.rule.strip_prefix(self.prefix.as_str()) else {
            return Err(unknown());
        };
        let fired = if self.app.moments().any(|moment| moment == name) {
            let moment = self.app.moment(name).await;
            match moment.filter(|moment| *moment <= scheduled.due) {
                Some(moment) => self.app.fire(name, moment).await,
                None => Ok(None),
            }
        } else {
            self.app.fire(name, scheduled.due).await
        };
        match fired {
            Ok(wake) => {
                if let Some(wake) = wake {
                    self.app.unwoken(&wake);
                }
                Ok(SecretText::plain("{}"))
            }
            Err(JobError::Unknown { .. }) => Err(unknown()),
            Err(failed) => Err(Failure::new(JOB_FAILED, failed.to_string())),
        }
    }
}

impl<C: Send + Sync + 'static> Function for Events<C> {
    async fn invoked(&self, invocation: Invocation) -> Result<SecretText, Failure> {
        let event = event::read(invocation.event());
        match event {
            Event::Sqs(records) => match &self.deliveries {
                Some(deliveries) => Ok(SecretText::plain(deliveries.delivered(records).await)),
                None => Err(Failure::new(
                    Failure::UNHANDLED_EVENT,
                    "the function has no queues, and was handed SQS's messages",
                )),
            },
            Event::Scheduled(scheduled) => self.fire(scheduled).await,
            Event::Other => match &self.otherwise {
                Some(otherwise) => otherwise.invoked_boxed(invocation).await,
                None => Err(Failure::new(
                    Failure::UNHANDLED_EVENT,
                    "the function takes HTTP requests, SQS's messages and scheduled events alone",
                )),
            },
            Event::Unreadable(why) => Err(Failure::new(Failure::UNREADABLE_EVENT, why)),
        }
    }
}

#[cfg(test)]
mod tests;
