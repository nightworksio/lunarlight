//! `WebDriver` `BiDi`, as JSON text frames: a command written with its id,
//! and a success, an error or an event read.
//!
//! Firefox speaks it at the WebSocket its remote debugging port names, and
//! a driver of any browser at the endpoint its session names. A run that
//! connects to a browser begins a session of its own with `session.new`,
//! and every command for a tab names the tab's browsing context.
//!
//! The commands a run sends are those of the W3C specification
//! (<https://w3c.github.io/webdriver-bidi/>).

use lunarlight_json::{Document, New, Node, Value};

use crate::error::{Error, Reason};
use crate::frame::{Frame, Message, hundredths, object, optional, string};
use crate::plan::Wait;
use crate::scripts::HOSTS;
use crate::wire::{Ask, Heard, WORLD, written};

/// The event a run subscribes to: a tab closed or crashed under it.
pub(crate) const DESTROYED: &str = "browsingContext.contextDestroyed";

/// The command `method` with `params`, an object, written with `id`.
///
/// ```
/// use lunarlight_browser::bidi::command;
/// use lunarlight_json::New;
///
/// let params = New::Object(vec![("type", New::String("tab"))]);
/// let frame = command(3, "browsingContext.create", params);
/// assert_eq!(
///     frame.as_str(),
///     r#"{"id":3,"method":"browsingContext.create","params":{"type":"tab"}}"#
/// );
/// ```
#[must_use]
pub fn command(id: u64, method: &str, params: New<'_>) -> Frame {
    let id = id.to_string();
    Frame::new(
        New::Object(vec![
            ("id", New::Number(&id)),
            ("method", New::String(method)),
            ("params", params),
        ])
        .compact(),
    )
}

/// What the frame `document` was read from is, by its `type`: `success`,
/// a reply; `error`, a failure, whose `id` is `null` where the browser
/// could not tell which command it answers; or `event`.
///
/// # Errors
///
/// [`Reason::Malformed`], at the member that is wrong or at the start of
/// the frame, where it is none of the three: a `type` that is none of
/// them, a success with no whole number as its `id` or no object as its
/// `result`, an error with an `id` that is neither a whole number nor
/// `null` or no string as its `error`, or an event with no string as its
/// `method` or no object as its `params`.
pub fn message<'a>(document: &'a Document<'_>) -> Result<Message<'a>, Error> {
    let root = document.root();
    let malformed = || Error::new(Reason::Malformed).at(0);
    match string(&root, "type") {
        Some("success") => Ok(Message::Reply {
            id: optional(&root, "id", Node::as_u64)?.ok_or_else(malformed)?,
            session: None,
            result: object(&root, "result").ok_or_else(malformed)?,
        }),
        Some("error") => {
            let id = optional(&root, "id", |id| match id.value() {
                Value::Null => Some(None),
                _ => id.as_u64().map(Some),
            })?;
            Ok(Message::Failure {
                id: id.flatten(),
                session: None,
                code: Some(string(&root, "error").ok_or_else(malformed)?),
            })
        }
        Some("event") => Ok(Message::Event {
            method: string(&root, "method").ok_or_else(malformed)?,
            session: None,
            params: Some(object(&root, "params").ok_or_else(malformed)?),
        }),
        _ => Err(malformed()),
    }
}

/// The command a run waits for the reply to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    New,
    Subscribe,
    Create,
    Viewport,
    Navigate,
    Call,
    Closed,
    Capture,
}

/// The protocol as a run speaks it: whether its session is begun, the tab
/// it holds, and the command it waits for.
#[derive(Debug, Default)]
pub(crate) struct Wire {
    /// The id of the command sent last. Each command takes the next, so a
    /// reply to one given up on is the reply to nothing.
    sent: u64,
    pending: Option<(u64, Step)>,
    begun: bool,
    context: Option<String>,
    view: (u32, u32, u32),
}

impl Wire {
    /// `method` sent with the next id, and its reply waited for as `step`.
    fn send(&mut self, step: Step, method: &str, params: New<'_>, out: &mut Vec<Frame>) {
        self.sent = self.sent.saturating_add(1);
        out.push(command(self.sent, method, params));
        self.pending = Some((self.sent, step));
    }

    /// A tab asked for.
    fn create(&mut self, out: &mut Vec<Frame>) {
        let params = New::Object(vec![("type", New::String("tab"))]);
        self.send(Step::Create, "browsingContext.create", params, out);
    }

    pub(crate) fn ask(&mut self, ask: &Ask<'_>, out: &mut Vec<Frame>) {
        let context = self.context.clone().unwrap_or_default();
        match *ask {
            Ask::Open {
                width,
                height,
                scale,
            } => {
                self.view = (width, height, scale);
                if self.begun {
                    self.create(out);
                } else {
                    let params = New::Object(vec![("capabilities", New::Object(vec![]))]);
                    self.send(Step::New, "session.new", params, out);
                }
            }
            Ask::Load { url, wait } => {
                let params = New::Object(vec![
                    ("context", New::String(&context)),
                    ("url", New::String(url)),
                    ("wait", New::String(wait.readiness())),
                ]);
                self.send(Step::Navigate, "browsingContext.navigate", params, out);
            }
            Ask::Call { script, arguments } => {
                let arguments = written(arguments, true);
                let params = calling(&context, script, New::Raw(arguments.as_str()));
                let params = New::Object(params);
                self.send(Step::Call, "script.callFunction", params, out);
            }
            Ask::Closed => {
                // An element is written with its shadow root and whether
                // that is closed, and with none of what is in either.
                let mut params = calling(&context, HOSTS, New::Array(vec![]));
                params.push((
                    "serializationOptions",
                    New::Object(vec![("maxDomDepth", New::Number("0"))]),
                ));
                let params = New::Object(params);
                self.send(Step::Closed, "script.callFunction", params, out);
            }
            Ask::Capture(rect) => {
                let (x, y) = (rect.x.to_string(), rect.y.to_string());
                let (width, height) = (rect.width.to_string(), rect.height.to_string());
                let clip = New::Object(vec![
                    ("type", New::String("box")),
                    ("x", New::Number(&x)),
                    ("y", New::Number(&y)),
                    ("width", New::Number(&width)),
                    ("height", New::Number(&height)),
                ]);
                let params = New::Object(vec![
                    ("context", New::String(&context)),
                    ("origin", New::String("document")),
                    (
                        "format",
                        New::Object(vec![("type", New::String("image/png"))]),
                    ),
                    ("clip", clip),
                ]);
                self.send(
                    Step::Capture,
                    "browsingContext.captureScreenshot",
                    params,
                    out,
                );
            }
            Ask::Close => {
                if self.context.take().is_some() {
                    self.sent = self.sent.saturating_add(1);
                    let params = New::Object(vec![("context", New::String(&context))]);
                    out.push(command(self.sent, "browsingContext.close", params));
                }
                self.pending = None;
            }
        }
    }

    pub(crate) fn heard<'a>(&mut self, message: &Message<'a>, out: &mut Vec<Frame>) -> Heard<'a> {
        match *message {
            Message::Event { method, params, .. } => {
                let destroyed = params.and_then(|params| string(&params, "context"));
                if method == DESTROYED
                    && self.context.is_some()
                    && destroyed == self.context.as_deref()
                {
                    self.context = None;
                    self.pending = None;
                    return Heard::Gone;
                }
                Heard::Nothing
            }
            Message::Reply { id, result, .. } => match self.pending {
                Some((awaited, step)) if awaited == id => {
                    self.pending = None;
                    self.replied(step, &result, out)
                }
                _ => Heard::Nothing,
            },
            // An error with no id answers a command the browser could not
            // read, which can only be the one waited for.
            Message::Failure { id, .. } => match self.pending {
                Some((awaited, step)) if id.is_none_or(|id| id == awaited) => {
                    self.pending = None;
                    Heard::Refused(if step == Step::Navigate {
                        Reason::Navigation
                    } else {
                        Reason::Refused
                    })
                }
                _ => Heard::Nothing,
            },
        }
    }

    /// The reply to `step`, and the command that follows it.
    fn replied<'a>(&mut self, step: Step, result: &Node<'a>, out: &mut Vec<Frame>) -> Heard<'a> {
        match step {
            Step::New => {
                let events = New::Array(vec![New::String(DESTROYED)]);
                let params = New::Object(vec![("events", events)]);
                self.send(Step::Subscribe, "session.subscribe", params, out);
            }
            Step::Subscribe => {
                self.begun = true;
                self.create(out);
            }
            Step::Create => {
                let Some(context) = string(result, "context") else {
                    return Heard::Refused(Reason::Malformed);
                };
                self.context = Some(context.to_owned());
                let (width, height, scale) = self.view;
                let (width, height) = (width.to_string(), height.to_string());
                let scale = hundredths(scale);
                let viewport = New::Object(vec![
                    ("width", New::Number(&width)),
                    ("height", New::Number(&height)),
                ]);
                let params = New::Object(vec![
                    ("context", New::String(context)),
                    ("viewport", viewport),
                    ("devicePixelRatio", New::Number(&scale)),
                ]);
                self.send(Step::Viewport, "browsingContext.setViewport", params, out);
            }
            Step::Viewport | Step::Navigate => return Heard::Done,
            Step::Call => {
                let wrote = answer(result)
                    .filter(|wrote| string(wrote, "type") == Some("string"))
                    .and_then(|wrote| string(&wrote, "value"));
                return wrote.map_or(Heard::Refused(Reason::BadMeasure), Heard::Answer);
            }
            Step::Closed => return closed(result),
            Step::Capture => {
                return string(result, "data")
                    .map_or(Heard::Refused(Reason::BadImage), Heard::Answer);
            }
        }
        Heard::Nothing
    }
}

/// The parameters of a call of `script` in the tab `context`, in a world of
/// its own.
fn calling<'a>(context: &'a str, script: &'a str, arguments: New<'a>) -> Vec<(&'a str, New<'a>)> {
    let target = New::Object(vec![
        ("context", New::String(context)),
        ("sandbox", New::String(WORLD)),
    ]);
    vec![
        ("functionDeclaration", New::String(script)),
        ("awaitPromise", New::Bool(false)),
        ("target", target),
        ("arguments", arguments),
        ("resultOwnership", New::String("none")),
    ]
}

/// What a function that was called answered with, where it threw nothing.
fn answer<'a>(result: &Node<'a>) -> Option<Node<'a>> {
    Some(*result)
        .filter(|result| string(result, "type") == Some("success"))
        .and_then(|result| object(&result, "result"))
}

/// How many of the elements a page answered with have a closed shadow root.
fn closed<'a>(result: &Node<'a>) -> Heard<'a> {
    let listed = answer(result).and_then(|answer| answer.get("value".into()));
    let Some(Value::Array(hosts)) = listed.map(|listed| listed.value()) else {
        return Heard::Refused(Reason::Malformed);
    };
    let mode = |host: &Node<'a>| {
        let root = object(&object(host, "value")?, "shadowRoot")?;
        string(&object(&root, "value")?, "mode")
    };
    let closed = hosts.items().filter(|host| mode(host) == Some("closed"));
    Heard::Count(u64::try_from(closed.count()).unwrap_or(u64::MAX))
}

impl Wait {
    /// The readiness state `BiDi`'s navigation waits for.
    pub(crate) const fn readiness(self) -> &'static str {
        match self {
            Self::Loaded => "complete",
            Self::Parsed => "interactive",
        }
    }
}

#[cfg(test)]
mod tests;
