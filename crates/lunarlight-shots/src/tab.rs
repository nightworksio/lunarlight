//! A tab tried as by a person: gone to an address in, told of keys and of
//! what an input method composes, and asked what it came to.
//!
//! It speaks the `DevTools` Protocol, which alone hands over what a screen
//! reader is handed, over the same socket a run is carried over.
//!
//! Nothing here waits for a length of time. A wait is for a reply, an event
//! or a truth of the page, and each has the time the tab was given to come,
//! after which [`TabError::Late`] names what did not.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_browser::cdp::{self, Exposed, Keystroke};
use lunarlight_browser::{CLOSE, Error, Frame, Limits, Message, read};
use lunarlight_clock::{Clock, later};
use lunarlight_json::{New, Node};
use lunarlight_socket::{Received, SocketError};
use serde_json::{Value as Json, json};

use crate::carry::Socket;

/// Why a tab did not do what it was asked.
#[derive(Debug)]
pub enum TabError {
    /// What was waited for did not come in time.
    Late(String),
    /// The browser refused this command.
    Refused(String),
    /// The page threw this.
    Threw(String),
    /// This names no key.
    NoKey(String),
    /// A frame was not read as the protocol writes one.
    Unread(Error),
    /// The browser closed the connection.
    Closed,
    /// The connection broke off.
    Lost(SocketError),
}

impl fmt::Display for TabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Late(what) => write!(f, "{what} did not come in time"),
            Self::Refused(what) => write!(f, "the browser refused {what}"),
            Self::Threw(what) => write!(f, "the page threw {what}"),
            Self::NoKey(key) => write!(f, "{key:?} names no key"),
            Self::Unread(error) => write!(f, "the browser was not understood: {error}"),
            Self::Closed => f.write_str("the browser closed the connection"),
            Self::Lost(error) => write!(f, "the browser was lost: {error}"),
        }
    }
}

impl std::error::Error for TabError {}

/// What the browser says once: a command answered, or an event.
enum Said {
    Reply(u64, Json),
    Refused(Option<u64>),
    Event(String, Json),
    /// Nothing for a tab, as a ping.
    Nothing,
}

/// A tab of the browser at the other end of `socket`, by the time of
/// `clock`. Letting go of it closes the socket.
pub struct Tab<S: Socket, C> {
    socket: S,
    clock: C,
    within: Duration,
    sent: u64,
    session: Option<String>,
    /// The events since something was last asked for.
    events: Vec<(String, Json)>,
}

impl<S: Socket, C> Drop for Tab<S, C> {
    fn drop(&mut self) {
        self.socket.close(CLOSE);
    }
}

impl<S: Socket, C: Clock> Tab<S, C> {
    /// A tab of its own, on a blank page. Whatever is asked of it has
    /// `within` to come.
    ///
    /// # Errors
    ///
    /// Where the browser refuses one, or is lost.
    pub fn open(socket: S, clock: C, within: Duration) -> Result<Self, TabError> {
        let mut tab = Self {
            socket,
            clock,
            within,
            sent: 0,
            session: None,
            events: Vec::new(),
        };
        let made = tab.ask("Target.createTarget", &json!({ "url": "about:blank" }))?;
        let target = json!({ "targetId": text(&made, "/targetId"), "flatten": true });
        let attached = tab.ask("Target.attachToTarget", &target)?;
        tab.session = text(&attached, "/sessionId").map(str::to_owned);
        tab.ask("Page.enable", &json!({}))?;
        Ok(tab)
    }

    /// The command `method` with `params`, and its result.
    ///
    /// # Errors
    ///
    /// Where the browser refuses it, does not answer, or is lost.
    pub fn ask(&mut self, method: &str, params: &Json) -> Result<Json, TabError> {
        let id = self.tell(method, params)?;
        self.reply(id, method)
    }

    /// Sends the command `method` with `params`, and waits for nothing: for
    /// one the browser answers only once a dialog it opens is. Answers the
    /// command's id. The events from before are forgotten.
    ///
    /// # Errors
    ///
    /// Where the browser is lost.
    pub fn tell(&mut self, method: &str, params: &Json) -> Result<u64, TabError> {
        self.events.clear();
        let id = self.next();
        let written = params.to_string();
        let session = self.session.as_deref();
        self.send(cdp::command(id, session, method, New::Raw(&written)))?;
        Ok(id)
    }

    /// What the event `name` carries, which came since something was last
    /// asked for or is waited for.
    ///
    /// # Errors
    ///
    /// Where it does not come, or the browser is lost.
    pub fn event(&mut self, name: &str) -> Result<Json, TabError> {
        let until = self.until_when();
        loop {
            let come = self.events.iter().position(|(event, _)| event == name);
            if let Some(at) = come {
                return Ok(self.events.remove(at).1);
            }
            self.hear(until, name)?;
        }
    }

    /// Goes to `address`, and waits for the page to have loaded.
    ///
    /// # Errors
    ///
    /// Where the browser cannot go there, the page does not load, or the
    /// browser is lost.
    pub fn go(&mut self, address: &str) -> Result<(), TabError> {
        let gone = self.ask("Page.navigate", &json!({ "url": address }))?;
        if let Some(error) = text(&gone, "/errorText") {
            return Err(TabError::Refused(format!("the page: {error}")));
        }
        self.until("document.readyState === 'complete'")
    }

    /// Presses the key `written` names, as [`Keystroke::read`] reads it, and
    /// lets go of it. What the page did at once is done by then.
    ///
    /// # Errors
    ///
    /// Where it names no key, or the browser is lost.
    pub fn press(&mut self, written: &str) -> Result<(), TabError> {
        let stroke = Keystroke::read(written).ok_or_else(|| TabError::NoKey(written.to_owned()))?;
        let (down, up) = (self.next(), self.next());
        let [pressed, let_go] = cdp::press(down, self.session.as_deref(), &stroke);
        self.send(pressed)?;
        self.reply(down, written)?;
        self.send(let_go)?;
        self.reply(up, written).map(drop)
    }

    /// Has an input method compose `text` where the focus is.
    ///
    /// # Errors
    ///
    /// Where the browser refuses it or is lost.
    pub fn compose(&mut self, text: &str) -> Result<(), TabError> {
        let id = self.next();
        self.send(cdp::compose(id, self.session.as_deref(), text))?;
        self.reply(id, "the composition").map(drop)
    }

    /// Writes `text` where the focus is, in the place of what is composed.
    ///
    /// # Errors
    ///
    /// Where the browser refuses it or is lost.
    pub fn insert(&mut self, text: &str) -> Result<(), TabError> {
        let id = self.next();
        self.send(cdp::insert(id, self.session.as_deref(), text))?;
        self.reply(id, "the text").map(drop)
    }

    /// What `expression` comes to in the page, once a promise is kept.
    ///
    /// # Errors
    ///
    /// Where the page throws, or the browser is lost.
    pub fn evaluate(&mut self, expression: &str) -> Result<Json, TabError> {
        let said = self.ask(
            "Runtime.evaluate",
            &json!({ "expression": expression, "awaitPromise": true, "returnByValue": true }),
        )?;
        if said.get("exceptionDetails").is_none() {
            return Ok(said.pointer("/result/value").cloned().unwrap_or_default());
        }
        // An error says what it is, and anything else thrown only that it
        // was.
        let what = text(&said, "/exceptionDetails/exception/description")
            .or_else(|| text(&said, "/exceptionDetails/text"))
            .unwrap_or_default();
        Err(TabError::Threw(what.to_owned()))
    }

    /// Waits until `expression` is true in the page, which looks at it each
    /// time it is about to draw.
    ///
    /// # Errors
    ///
    /// Where it does not come true, the page throws, or the browser is lost.
    pub fn until(&mut self, expression: &str) -> Result<(), TabError> {
        let looking = format!(
            "new Promise((done, failed) => {{ const look = () => {{ try {{ \
             if ({expression}) {{ done(true); }} else {{ requestAnimationFrame(look); }} \
             }} catch (error) {{ failed(error); }} }}; look(); }})"
        );
        match self.evaluate(&looking) {
            Err(TabError::Late(_)) => Err(TabError::Late(expression.to_owned())),
            other => other.map(drop),
        }
    }

    /// The page's elements as a screen reader is handed them.
    ///
    /// # Errors
    ///
    /// Where the browser is lost, or what it answers is no tree.
    pub fn tree(&mut self) -> Result<Vec<Exposed>, TabError> {
        let id = self.next();
        self.send(cdp::tree(id, self.session.as_deref()))?;
        let result = self.reply(id, "the tree")?.to_string();
        let document = read(&result, Limits::default()).map_err(TabError::Unread)?;
        cdp::exposed(&document.root()).map_err(TabError::Unread)
    }

    /// The id of the next command.
    const fn next(&mut self) -> u64 {
        self.sent = self.sent.saturating_add(1);
        self.sent
    }

    /// When what is waited for from here on is late.
    fn until_when(&self) -> Timestamp {
        later(self.clock.now(), self.within)
    }

    fn send(&mut self, frame: Frame) -> Result<(), TabError> {
        self.socket.send(frame).map_err(TabError::Lost)
    }

    /// The result of the command `id`, which `what` names.
    fn reply(&mut self, id: u64, what: &str) -> Result<Json, TabError> {
        let until = self.until_when();
        loop {
            match self.hear(until, what)? {
                Said::Reply(to, result) if to == id => return Ok(result),
                Said::Refused(to) if to == Some(id) => {
                    return Err(TabError::Refused(what.to_owned()));
                }
                _ => {}
            }
        }
    }

    /// What the browser says next, an event kept too, where it says
    /// anything before `until`, when `what` is late.
    fn hear(&mut self, until: Timestamp, what: &str) -> Result<Said, TabError> {
        let left = until.duration_since(self.clock.now());
        let left = Duration::try_from(left).unwrap_or(Duration::ZERO);
        if left.is_zero() {
            return Err(TabError::Late(what.to_owned()));
        }
        let said = match self.socket.receive(left).map_err(TabError::Lost)? {
            Some(Received::Text(text)) => said(&text).map_err(TabError::Unread)?,
            Some(Received::Closed(_)) => return Err(TabError::Closed),
            _ => Said::Nothing,
        };
        if let Said::Event(name, params) = said {
            self.events.push((name, params));
            return Ok(Said::Nothing);
        }
        Ok(said)
    }
}

/// The text at `path` in `json`.
fn text<'a>(json: &'a Json, path: &str) -> Option<&'a str> {
    json.pointer(path)?.as_str()
}

/// What the frame `text` says.
fn said(text: &str) -> Result<Said, Error> {
    let value = |node: &Node<'_>| serde_json::from_str(node.raw()).unwrap_or_default();
    let document = read(text, Limits::default())?;
    Ok(match cdp::message(&document)? {
        Message::Reply { id, result, .. } => Said::Reply(id, value(&result)),
        Message::Failure { id, .. } => Said::Refused(id),
        Message::Event { method, params, .. } => Said::Event(
            method.to_owned(),
            params.as_ref().map(value).unwrap_or_default(),
        ),
    })
}

#[cfg(test)]
mod tests;
