//! The seam between the shots and the protocol a browser speaks: the few
//! things a run asks of a browser, and what a frame came to for the one
//! asked last.

use std::fmt;

use lunarlight_json::{Document, New};

use crate::error::Reason;
use crate::frame::Frame;
use crate::plan::{Rect, Wait};
use crate::{bidi, cdp};

/// The function a page's marked elements are measured by, the same text
/// in every run and for both protocols.
///
/// It is handed the marker and how many elements a run shoots as
/// arguments, and nothing of a plan is ever written into its text: a text
/// that is one constant cannot be made to say something else by a marker.
/// It answers with JSON text of its own making, the page's size and for
/// each marked element its name and its box in whole CSS pixels of the
/// document, the box grown to the pixels it touches. It reads one element
/// more than a run shoots, so that the reader sees there are too many
/// without the page deciding how long the answer is.
///
/// A box is measured this way rather than by the `DevTools` Protocol's box
/// model because one call measures every element at one moment of the
/// layout, where a call for each element measures each at another; and
/// because the same function serves both protocols, so there is one
/// reader of its answer to hold to its bounds. It runs in a world of its
/// own, where a page's scripts cannot have replaced what it calls.
pub const SCRIPT: &str = "function(marker,most){\
var root=document.documentElement,body=document.body,\
width=Math.max(root.scrollWidth,root.clientWidth,body?body.scrollWidth:0),\
height=Math.max(root.scrollHeight,root.clientHeight,body?body.scrollHeight:0),\
found=document.querySelectorAll('['+marker+']'),elements=[];\
for(var at=0;at<found.length&&at<=most;at++){\
var box=found[at].getBoundingClientRect(),\
left=Math.floor(box.left+window.scrollX),top=Math.floor(box.top+window.scrollY);\
elements.push([String(found[at].getAttribute(marker)),left,top,\
Math.ceil(box.right+window.scrollX)-left,Math.ceil(box.bottom+window.scrollY)-top]);}\
return JSON.stringify({width:width,height:height,elements:elements});}";

/// The name of the world the measuring function runs in, apart from the
/// page's own scripts.
pub const WORLD: &str = "lunarlight";

/// The protocol a browser speaks over its WebSocket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Protocol {
    /// The Chrome `DevTools` Protocol, which Chrome, Chromium and Edge speak
    /// at the endpoint their remote debugging port names.
    Cdp,
    /// `WebDriver` `BiDi`, which Firefox speaks at its remote debugging port,
    /// and a driver of any browser at the endpoint its session names.
    Bidi,
}

impl Protocol {
    /// Every protocol, in the order of the variants.
    pub const ALL: [Self; 2] = [Self::Cdp, Self::Bidi];

    /// Its name, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cdp => "cdp",
            Self::Bidi => "bidi",
        }
    }
}

/// What a run asks of a browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ask<'a> {
    /// A tab of its own, with this viewport in CSS pixels and this many
    /// hundredths of a device pixel to each.
    Open { width: u32, height: u32, scale: u32 },
    /// The page at this address, loaded as far as the wait says.
    Load { url: &'a str, wait: Wait },
    /// This function of the crate's, called with these arguments in a world
    /// of its own.
    Call {
        script: &'static str,
        arguments: &'a [Argument<'a>],
    },
    /// How many closed shadow roots the page has.
    Closed,
    /// A PNG of this rectangle of the document.
    Capture(Rect),
    /// The tab closed. Nothing is waited for.
    Close,
}

/// What a function of the crate's is called with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Argument<'a> {
    /// A text, which may be a secret.
    Text(&'a str),
    /// A whole number.
    Number(i64),
}

impl fmt::Debug for Argument<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "Text({} bytes)", text.len()),
            Self::Number(number) => write!(f, "Number({number})"),
        }
    }
}

/// `arguments` as a protocol writes them, each an object that holds its
/// value, and where `typed` its type before that: in a frame, which shows
/// nothing of what it holds.
pub(crate) fn written(arguments: &[Argument<'_>], typed: bool) -> Frame {
    let each = arguments.iter().map(|argument| {
        let digits;
        let (kind, value) = match argument {
            Argument::Text(text) => ("string", New::String(text)),
            Argument::Number(number) => {
                digits = number.to_string();
                ("number", New::Number(&digits))
            }
        };
        let kind = typed.then_some(("type", New::String(kind)));
        let members = kind.into_iter().chain([("value", value)]);
        New::Object(members.collect()).compact()
    });
    Frame::new(format!("[{}]", each.collect::<Vec<_>>().join(",")))
}

/// What a frame came to for the one thing a run asked last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heard<'a> {
    /// Nothing yet: the frame is not for the run, or a step of several.
    Nothing,
    /// It is done, and answers with nothing: the tab is open, or the page
    /// loaded.
    Done,
    /// It is done, and answers with this text: what the measuring function
    /// wrote, or a capture in base64.
    Answer(&'a str),
    /// It is done, and answers with this number.
    Count(u64),
    /// It was not done.
    Refused(Reason),
    /// The tab is gone.
    Gone,
}

/// A browser's protocol, as a run speaks it.
#[derive(Debug)]
pub(crate) enum Wire {
    Cdp(cdp::Wire),
    Bidi(bidi::Wire),
}

impl Wire {
    pub(crate) fn new(protocol: Protocol) -> Self {
        match protocol {
            Protocol::Cdp => Self::Cdp(cdp::Wire::default()),
            Protocol::Bidi => Self::Bidi(bidi::Wire::default()),
        }
    }

    /// The frames that begin `ask`, onto `out`.
    pub(crate) fn ask(&mut self, ask: &Ask<'_>, out: &mut Vec<Frame>) {
        match self {
            Self::Cdp(wire) => wire.ask(ask, out),
            Self::Bidi(wire) => wire.ask(ask, out),
        }
    }

    /// What the frame `document` was read from came to, and the frames
    /// that go on with what was asked, onto `out`.
    pub(crate) fn heard<'a>(
        &mut self,
        document: &'a Document<'_>,
        out: &mut Vec<Frame>,
    ) -> Heard<'a> {
        let heard = match self {
            Self::Cdp(wire) => cdp::message(document).map(|message| wire.heard(&message, out)),
            Self::Bidi(wire) => bidi::message(document).map(|message| wire.heard(&message, out)),
        };
        heard.unwrap_or_else(|error| Heard::Refused(error.reason()))
    }
}

/// What a test of either protocol tells a wire and hears of it.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::frame::{Limits, read};

    /// What `wire` came to on the frame `frame`, as it shows itself, and
    /// the frames it went on with.
    pub(crate) fn heard(wire: &mut Wire, frame: &str) -> (String, Vec<String>) {
        let document = read(frame, Limits::default()).unwrap();
        let mut out = Vec::new();
        let heard = format!("{:?}", wire.heard(&document, &mut out));
        (heard, out.into_iter().map(Frame::into_string).collect())
    }

    /// The frames that begin `ask` on `wire`.
    pub(crate) fn asked(wire: &mut Wire, ask: &Ask<'_>) -> Vec<String> {
        let mut out = Vec::new();
        wire.ask(ask, &mut out);
        out.into_iter().map(Frame::into_string).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_protocol_has_its_own_name() {
        let names: Vec<&str> = Protocol::ALL.into_iter().map(Protocol::name).collect();
        assert_eq!(names, ["cdp", "bidi"]);
    }

    #[test]
    fn an_argument_shows_a_number_and_only_how_long_a_text_is() {
        let shown = format!("{:?}", [Argument::Text("hunter2"), Argument::Number(-3)]);
        assert_eq!(shown, "[Text(7 bytes), Number(-3)]");
    }

    #[test]
    fn the_measuring_function_is_one_constant_that_takes_its_arguments() {
        assert!(SCRIPT.starts_with("function(marker,most){"));
        assert!(
            SCRIPT.ends_with(
                "return JSON.stringify({width:width,height:height,elements:elements});}"
            )
        );
        assert!(!SCRIPT.contains("data-"), "no marker is written into it");
        assert!(!SCRIPT.contains('"'), "it is written into JSON unescaped");
        assert!(!SCRIPT.contains('\n'));
    }
}
