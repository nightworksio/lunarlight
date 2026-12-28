//! The Chrome `DevTools` Protocol, as JSON text frames: a command written
//! with its id and the session it is for, and a reply, an error or an
//! event read.
//!
//! Chrome, Chromium and Edge speak it at the WebSocket their remote
//! debugging port names. A run is attached to the tab it opens with
//! `flatten`, so every command for the tab carries the tab's `sessionId`
//! over the one socket, and every reply and event of the tab names it.
//!
//! The commands a run sends are the stable ones of the published
//! protocol (<https://chromedevtools.github.io/devtools-protocol/>), but
//! for `captureBeyondViewport`, which the protocol marks as experimental
//! and every full-page capture is taken with.
//!
//! Beside them are the commands that try a page as a person does: [`press`]
//! a key, [`compose`] a text by an input method, and read the [`tree`] of
//! what a screen reader is handed. The protocol marks the last two as
//! experimental.

mod keys;
mod seen;

use lunarlight_json::{Document, New, Node, Value};

use crate::error::{Error, Reason};
use crate::frame::{Frame, Message, hundredths, object, optional, string};
use crate::plan::Wait;
use crate::wire::{Ask, Heard, WORLD, written};

pub use keys::{HELD, KEYS, Keystroke, compose, insert, press};
pub use seen::{Exposed, exposed, tree};

/// The lifecycle events of how many navigations a run remembers while it
/// waits for the reply that names its own: a page with frames reaches a
/// few of them before its own, and more than this only by flooding.
pub(crate) const MOST_REACHED: usize = 8;

/// The command `method` with `params`, an object, written with `id`, for
/// the tab attached as `session` or, with none, for the browser.
///
/// ```
/// use lunarlight_browser::cdp::command;
/// use lunarlight_json::New;
///
/// let frame = command(7, Some("S1"), "Page.enable", New::Object(vec![]));
/// assert_eq!(
///     frame.as_str(),
///     r#"{"id":7,"method":"Page.enable","params":{},"sessionId":"S1"}"#
/// );
/// ```
#[must_use]
pub fn command(id: u64, session: Option<&str>, method: &str, params: New<'_>) -> Frame {
    let id = id.to_string();
    let mut members = vec![
        ("id", New::Number(&id)),
        ("method", New::String(method)),
        ("params", params),
    ];
    if let Some(session) = session {
        members.push(("sessionId", New::String(session)));
    }
    Frame::new(New::Object(members).compact())
}

/// What the frame `document` was read from is: with an `id`, a reply where
/// it has a `result` and a failure where it has an `error`; with a
/// `method` and no `id`, an event.
///
/// # Errors
///
/// [`Reason::Malformed`], at the member that is wrong or at the start of
/// the frame, where it is none of the three: an `id` that is no whole
/// number, an `id` with neither an object as its `result` nor one as its
/// `error`, no `id` and no `method` that is a string, `params` that are no
/// object, or a `sessionId` that is no string.
pub fn message<'a>(document: &'a Document<'_>) -> Result<Message<'a>, Error> {
    let root = document.root();
    let session = optional(&root, "sessionId", Node::as_str)?;
    let malformed = || Error::new(Reason::Malformed).at(0);
    if let Some(id) = optional(&root, "id", Node::as_u64)? {
        if let Some(error) = object(&root, "error") {
            let code = error
                .get("code".into())
                .and_then(|code| match code.value() {
                    Value::Number(written) => Some(written),
                    _ => None,
                });
            return Ok(Message::Failure {
                id: Some(id),
                session,
                code,
            });
        }
        let result = object(&root, "result").ok_or_else(malformed)?;
        return Ok(Message::Reply {
            id,
            session,
            result,
        });
    }
    let method = string(&root, "method").ok_or_else(malformed)?;
    let params = match root.get("params".into()) {
        None => None,
        Some(params) if matches!(params.value(), Value::Object(_)) => Some(params),
        Some(params) => return Err(Error::new(Reason::Malformed).at(params.span().start)),
    };
    Ok(Message::Event {
        method,
        session,
        params,
    })
}

/// The command a run waits for the reply to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Create,
    Attach,
    Enable,
    Lifecycle,
    Metrics,
    Navigate,
    World,
    Call,
    Closed,
    Capture,
}

/// The protocol as a run speaks it: the tab it holds, and the command it
/// waits for.
#[derive(Debug, Default)]
pub(crate) struct Wire {
    /// The id of the command sent last. Each command takes the next, so a
    /// reply to one given up on is the reply to nothing.
    sent: u64,
    pending: Option<(u64, Step)>,
    target: Option<String>,
    session: Option<String>,
    frame: Option<String>,
    /// The navigation whose lifecycle is waited for.
    loader: Option<String>,
    /// The navigations that reached what is waited for before the reply to
    /// `Page.navigate` named the run's own.
    reached: Vec<String>,
    view: (u32, u32, u32),
    wait: Wait,
    /// The function that is called once its world is made, and its
    /// arguments.
    call: Option<(&'static str, Frame)>,
}

impl Wire {
    /// `method` sent with the next id, for the tab where the run is
    /// attached to one, and its reply waited for as `step`.
    fn send(&mut self, step: Step, method: &str, params: New<'_>, out: &mut Vec<Frame>) {
        self.sent = self.sent.saturating_add(1);
        out.push(command(self.sent, self.session.as_deref(), method, params));
        self.pending = Some((self.sent, step));
    }

    /// Nothing held of a tab, and nothing waited for.
    fn clear(&mut self) {
        self.pending = None;
        self.target = None;
        self.session = None;
        self.frame = None;
        self.loader = None;
        self.reached.clear();
    }

    pub(crate) fn ask(&mut self, ask: &Ask<'_>, out: &mut Vec<Frame>) {
        match *ask {
            Ask::Open {
                width,
                height,
                scale,
            } => {
                self.view = (width, height, scale);
                let params = New::Object(vec![("url", New::String("about:blank"))]);
                self.send(Step::Create, "Target.createTarget", params, out);
            }
            Ask::Load { url, wait } => {
                self.wait = wait;
                // A tab says where its blank page got to as soon as it is
                // listened to, and none of that is this navigation's.
                self.reached.clear();
                let params = New::Object(vec![("url", New::String(url))]);
                self.send(Step::Navigate, "Page.navigate", params, out);
            }
            Ask::Call { script, arguments } => {
                self.call = Some((script, written(arguments, false)));
                let frame = self.frame.clone().unwrap_or_default();
                let params = New::Object(vec![
                    ("frameId", New::String(&frame)),
                    ("worldName", New::String(WORLD)),
                ]);
                self.send(Step::World, "Page.createIsolatedWorld", params, out);
            }
            Ask::Closed => {
                let params = New::Object(vec![("computedStyles", New::Array(vec![]))]);
                self.send(Step::Closed, "DOMSnapshot.captureSnapshot", params, out);
            }
            Ask::Capture(rect) => {
                let (x, y) = (rect.x.to_string(), rect.y.to_string());
                let (width, height) = (rect.width.to_string(), rect.height.to_string());
                let clip = New::Object(vec![
                    ("x", New::Number(&x)),
                    ("y", New::Number(&y)),
                    ("width", New::Number(&width)),
                    ("height", New::Number(&height)),
                    ("scale", New::Number("1")),
                ]);
                let params = New::Object(vec![
                    ("format", New::String("png")),
                    ("clip", clip),
                    ("captureBeyondViewport", New::Bool(true)),
                ]);
                self.send(Step::Capture, "Page.captureScreenshot", params, out);
            }
            Ask::Close => {
                if let Some(target) = self.target.take() {
                    self.sent = self.sent.saturating_add(1);
                    let params = New::Object(vec![("targetId", New::String(&target))]);
                    out.push(command(self.sent, None, "Target.closeTarget", params));
                }
                self.clear();
            }
        }
    }

    pub(crate) fn heard<'a>(&mut self, message: &Message<'a>, out: &mut Vec<Frame>) -> Heard<'a> {
        match *message {
            Message::Event {
                method,
                session,
                params,
            } => self.event(method, session, params.as_ref()),
            Message::Reply { id, result, .. } => match self.pending {
                Some((awaited, step)) if awaited == id => {
                    self.pending = None;
                    self.replied(step, &result, out)
                }
                _ => Heard::Nothing,
            },
            Message::Failure { id, .. } => match self.pending {
                Some((awaited, step)) if Some(awaited) == id => {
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
        let malformed = Heard::Refused(Reason::Malformed);
        match step {
            Step::Create => {
                let Some(target) = string(result, "targetId") else {
                    return malformed;
                };
                self.target = Some(target.to_owned());
                let params = New::Object(vec![
                    ("targetId", New::String(target)),
                    ("flatten", New::Bool(true)),
                ]);
                self.send(Step::Attach, "Target.attachToTarget", params, out);
            }
            Step::Attach => {
                let Some(session) = string(result, "sessionId") else {
                    return malformed;
                };
                self.session = Some(session.to_owned());
                self.send(Step::Enable, "Page.enable", New::Object(vec![]), out);
            }
            Step::Enable => {
                let params = New::Object(vec![("enabled", New::Bool(true))]);
                self.send(
                    Step::Lifecycle,
                    "Page.setLifecycleEventsEnabled",
                    params,
                    out,
                );
            }
            Step::Lifecycle => {
                let (width, height, scale) = self.view;
                let (width, height) = (width.to_string(), height.to_string());
                let scale = hundredths(scale);
                let params = New::Object(vec![
                    ("width", New::Number(&width)),
                    ("height", New::Number(&height)),
                    ("deviceScaleFactor", New::Number(&scale)),
                    ("mobile", New::Bool(false)),
                ]);
                self.send(
                    Step::Metrics,
                    "Emulation.setDeviceMetricsOverride",
                    params,
                    out,
                );
            }
            Step::Metrics => return Heard::Done,
            Step::Navigate => return self.navigated(result),
            Step::World => return self.world(result, out),
            Step::Call => return called(result),
            Step::Closed => return closed(result),
            Step::Capture => {
                return string(result, "data")
                    .map_or(Heard::Refused(Reason::BadImage), Heard::Answer);
            }
        }
        Heard::Nothing
    }

    /// The reply to `Page.createIsolatedWorld`: the function is called in the
    /// world it names.
    fn world<'a>(&mut self, result: &Node<'_>, out: &mut Vec<Frame>) -> Heard<'a> {
        let context = result
            .get("executionContextId".into())
            .and_then(|id| id.as_u64());
        let Some(context) = context else {
            return Heard::Refused(Reason::Malformed);
        };
        let context = context.to_string();
        let (script, arguments) = self
            .call
            .take()
            .unwrap_or(("", Frame::new("[]".to_owned())));
        let params = New::Object(vec![
            ("functionDeclaration", New::String(script)),
            ("executionContextId", New::Number(&context)),
            ("arguments", New::Raw(arguments.as_str())),
            ("returnByValue", New::Bool(true)),
        ]);
        let id = self.sent.saturating_add(1);
        let frame = command(
            id,
            self.session.as_deref(),
            "Runtime.callFunctionOn",
            params,
        );
        self.sent = id;
        self.pending = Some((id, Step::Call));
        out.push(frame);
        Heard::Nothing
    }

    /// The reply to `Page.navigate`: the page is loaded where the browser
    /// began no navigation or its navigation reached what is waited for
    /// already, and waited for otherwise.
    fn navigated<'a>(&mut self, result: &Node<'a>) -> Heard<'a> {
        if string(result, "errorText").is_some_and(|said| !said.is_empty()) {
            return Heard::Refused(Reason::Navigation);
        }
        let Some(frame) = string(result, "frameId") else {
            return Heard::Refused(Reason::Malformed);
        };
        self.frame = Some(frame.to_owned());
        match string(result, "loaderId") {
            Some(loader) if !self.reached.iter().any(|reached| reached == loader) => {
                self.loader = Some(loader.to_owned());
                Heard::Nothing
            }
            _ => Heard::Done,
        }
    }

    /// An event: the navigation waited for reaching what is waited for,
    /// or the tab gone.
    fn event<'a>(
        &mut self,
        method: &str,
        session: Option<&str>,
        params: Option<&Node<'_>>,
    ) -> Heard<'a> {
        let ours = session.is_some() && session == self.session.as_deref();
        let named = |key: &str| params.and_then(|params| string(params, key));
        let gone = match method {
            "Page.lifecycleEvent" => {
                if ours && named("name") == Some(self.wait.lifecycle()) {
                    return self.reached(named("loaderId"));
                }
                // A page whose script goes on before it is loaded never is:
                // the document its frame begins next is waited for instead.
                if ours
                    && self.loader.is_some()
                    && named("name") == Some("init")
                    && named("frameId") == self.frame.as_deref()
                    && let Some(next) = named("loaderId")
                {
                    self.loader = Some(next.to_owned());
                }
                false
            }
            "Inspector.targetCrashed" => ours,
            "Target.targetCrashed" | "Target.targetDestroyed" => {
                self.target.is_some() && named("targetId") == self.target.as_deref()
            }
            "Target.detachedFromTarget" => {
                self.session.is_some() && named("sessionId") == self.session.as_deref()
            }
            _ => false,
        };
        if gone {
            self.clear();
            return Heard::Gone;
        }
        Heard::Nothing
    }

    /// The navigation `loader` reached what is waited for.
    fn reached<'a>(&mut self, loader: Option<&str>) -> Heard<'a> {
        let Some(loader) = loader else {
            return Heard::Nothing;
        };
        if self.loader.as_deref() == Some(loader) {
            self.loader = None;
            return Heard::Done;
        }
        if self.reached.len() >= MOST_REACHED {
            self.reached.remove(0);
        }
        self.reached.push(loader.to_owned());
        Heard::Nothing
    }
}

/// The reply to `DOMSnapshot.captureSnapshot`: how many shadow roots of its
/// documents are closed. The snapshot is flat, each root a number that
/// names its kind in one list of strings, so a page nested deep is read as
/// any other.
fn closed<'a>(result: &Node<'a>) -> Heard<'a> {
    let list = |node: Option<Node<'a>>| match node.map(|node| node.value()) {
        Some(Value::Array(list)) => Some(list),
        _ => None,
    };
    let strings = list(result.get("strings".into()));
    let documents = list(result.get("documents".into()));
    let (Some(strings), Some(documents)) = (strings, documents) else {
        return Heard::Refused(Reason::Malformed);
    };
    let strings: Vec<_> = strings.items().map(|string| string.as_str()).collect();
    let named = |kind: Node<'a>| {
        let at = usize::try_from(kind.as_u64()?).ok()?;
        *strings.get(at)?
    };
    let kinds = documents.items().filter_map(|document| {
        let nodes = object(&document, "nodes")?;
        list(object(&nodes, "shadowRootType")?.get("value".into()))
    });
    let closed = kinds
        .flat_map(|kinds| kinds.items())
        .filter(|kind| named(*kind) == Some("closed"));
    Heard::Count(u64::try_from(closed.count()).unwrap_or(u64::MAX))
}

/// The reply to `Runtime.callFunctionOn`: what the function called
/// wrote, where it wrote a string and threw nothing.
fn called<'a>(result: &Node<'a>) -> Heard<'a> {
    let wrote = object(result, "result")
        .filter(|wrote| string(wrote, "type") == Some("string"))
        .and_then(|wrote| string(&wrote, "value"));
    match wrote {
        Some(wrote) if result.get("exceptionDetails".into()).is_none() => Heard::Answer(wrote),
        _ => Heard::Refused(Reason::BadMeasure),
    }
}

impl Wait {
    /// The name the `DevTools` Protocol's lifecycle event has for it.
    pub(crate) const fn lifecycle(self) -> &'static str {
        match self {
            Self::Loaded => "load",
            Self::Parsed => "DOMContentLoaded",
        }
    }
}

#[cfg(test)]
mod tests;
