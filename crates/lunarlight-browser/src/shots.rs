//! Screenshots of a page's marked elements, as a state machine that does
//! no I/O: frames and time in; frames to send, a wait, each page's result
//! or failure, and the end out.
//!
//! For each page of its plan, in turn, a run opens a tab of its own, sets
//! its viewport, goes to the page and waits for it to load, lets it settle
//! where the plan says so, measures it with [`SCRIPT`](crate::SCRIPT),
//! captures the whole of it, captures each marked element with a clip of
//! its own, and closes the tab. The browser crops: a run holds no image
//! code, and checks only that each capture is a PNG.
//!
//! A page that cannot be shot fails with its [`Reason`] and the run goes
//! on to the next, in a new tab, so that one page's crash or its silence
//! costs that page alone.

use jiff::Timestamp;
use lunarlight_clock::later;

use crate::error::Reason;
use crate::frame::{self, Frame};
use crate::page::{Page, measured, png};
use crate::plan::{Address, Plan};
use crate::wire::{Ask, Heard, Protocol, Wire};

/// A page that was not shot, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    index: usize,
    url: Address,
    reason: Reason,
}

impl Failed {
    /// The page's number in the plan, from 0.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// The page's address, as the plan holds it.
    #[must_use]
    pub const fn url(&self) -> &Address {
        &self.url
    }

    /// Why it was not shot.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }
}

/// What the caller does next, as a run tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Effect {
    /// Send this text frame to the browser.
    Send(Frame),
    /// Nothing more to do until a frame arrives or this time comes; then
    /// call [`Shots::tick`]. It is the last effect of every call while the
    /// run goes on, and names the same time as [`Shots::deadline`].
    Wait(Timestamp),
    /// A page was shot.
    Page(Page),
    /// A page was not shot.
    Failed(Failed),
    /// Every page was shot or failed: the run is over, and does nothing
    /// more.
    Done,
}

/// Where a run is with the page it is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Not started.
    Idle,
    /// A tab is asked for.
    Opening,
    /// The page is asked for.
    Loading,
    /// The page is loaded, and left alone until this time.
    Settling(Timestamp),
    /// The measuring function is called.
    Measuring,
    /// The whole page is captured.
    Whole,
    /// The element of this number is captured.
    Element(usize),
    /// Over.
    Done,
}

/// A run of a [`Plan`] against one browser, over one connection.
///
/// The caller opens the WebSocket, calls [`start`](Self::start), sends
/// each [`Effect::Send`], hands over each text frame it receives with
/// [`received`](Self::received), calls [`tick`](Self::tick) at the time
/// [`deadline`](Self::deadline) names, and says with
/// [`closed`](Self::closed) that the connection ended.
/// [`Driven`](crate::Driven) does all of that over a socket.
#[derive(Debug)]
pub struct Shots {
    plan: Plan,
    wire: Wire,
    /// The number of the page the run is at.
    at: usize,
    stage: Stage,
    /// When the page the run is at fails for its time.
    due: Option<Timestamp>,
    /// The page the run is at, measured and not yet all shot.
    held: Option<Page>,
}

/// `ask` asked of `wire`, its frames onto `out` as effects.
fn asked(wire: &mut Wire, ask: &Ask<'_>, out: &mut Vec<Effect>) {
    let mut frames = Vec::new();
    wire.ask(ask, &mut frames);
    out.extend(frames.into_iter().map(Effect::Send));
}

impl Shots {
    /// A run of `plan` against a browser that speaks `protocol`. It does
    /// nothing until it is [started](Self::start).
    #[must_use]
    pub fn new(plan: Plan, protocol: Protocol) -> Self {
        Self {
            plan,
            wire: Wire::new(protocol),
            at: 0,
            stage: Stage::Idle,
            due: None,
            held: None,
        }
    }

    /// The plan it runs.
    #[must_use]
    pub const fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The most bytes of a frame it reads: what the socket it is carried
    /// over is told to read.
    #[must_use]
    pub fn most_bytes(&self) -> usize {
        self.plan.limits.most_bytes()
    }

    /// When it next wants [`tick`](Self::tick): when the page it is at
    /// has settled, or fails for its time. None before it starts and once
    /// it is over.
    #[must_use]
    pub fn deadline(&self) -> Option<Timestamp> {
        match self.stage {
            Stage::Settling(until) => self.due.map(|due| due.min(until)),
            _ => self.due,
        }
    }

    /// The effects of starting at `now`: the first page's tab asked for.
    /// A run that was started already only waits.
    pub fn start(&mut self, now: Timestamp) -> Vec<Effect> {
        let mut out = Vec::new();
        if self.stage == Stage::Idle {
            self.begin(now, &mut out);
        }
        self.waiting(out)
    }

    /// The effects of the text frame `frame` received at `now`.
    ///
    /// A frame that cannot be read fails the page the run is at, with the
    /// reason it was refused for: a run cannot tell whether it was the
    /// answer it waits for. One received once the page's time is over
    /// is not read, and the page fails for its time.
    pub fn received(&mut self, now: Timestamp, frame: &str) -> Vec<Effect> {
        if self.late(now) {
            return self.tick(now);
        }
        let mut out = Vec::new();
        if matches!(self.stage, Stage::Idle | Stage::Done) {
            return out;
        }
        match frame::read(frame, self.plan.limits) {
            Err(error) => self.fail(now, error.reason(), &mut out),
            Ok(document) => {
                let mut frames = Vec::new();
                let heard = self.wire.heard(&document, &mut frames);
                out.extend(frames.into_iter().map(Effect::Send));
                match heard {
                    Heard::Nothing => {}
                    Heard::Refused(reason) => self.fail(now, reason, &mut out),
                    Heard::Gone => self.fail(now, Reason::Crashed, &mut out),
                    Heard::Done => self.done(now, &mut out),
                    Heard::Answer(text) => self.answered(now, text, &mut out),
                }
            }
        }
        self.waiting(out)
    }

    /// The effects of the time being `now`: the page the run is at failed
    /// where its time is over, or measured where it has settled.
    pub fn tick(&mut self, now: Timestamp) -> Vec<Effect> {
        let mut out = Vec::new();
        if self.late(now) {
            self.fail(now, Reason::TimedOut, &mut out);
        } else if let Stage::Settling(until) = self.stage
            && until <= now
        {
            self.measure(&mut out);
        }
        self.waiting(out)
    }

    /// The effects of the connection ending: the page the run is at and
    /// every page after it failed as [`Reason::Closed`], and the end.
    pub fn closed(&mut self) -> Vec<Effect> {
        let mut out = Vec::new();
        if self.stage == Stage::Done {
            return out;
        }
        for (index, url) in self.plan.urls.iter().enumerate().skip(self.at) {
            out.push(Effect::Failed(Failed {
                index,
                url: url.clone(),
                reason: Reason::Closed,
            }));
        }
        self.finish(&mut out);
        out
    }

    /// Whether the time of the page the run is at is over at `now`.
    fn late(&self, now: Timestamp) -> bool {
        self.due.is_some_and(|due| due <= now)
    }

    /// `out`, with the wait that ends every call of a run that goes on.
    fn waiting(&self, mut out: Vec<Effect>) -> Vec<Effect> {
        out.extend(self.deadline().map(Effect::Wait));
        out
    }

    /// The run over.
    fn finish(&mut self, out: &mut Vec<Effect>) {
        self.stage = Stage::Done;
        self.due = None;
        self.held = None;
        out.push(Effect::Done);
    }

    /// The page the run is at begun, in a tab of its own; or the run over
    /// where there is none.
    fn begin(&mut self, now: Timestamp, out: &mut Vec<Effect>) {
        if self.at >= self.plan.urls.len() {
            self.finish(out);
            return;
        }
        self.due = Some(later(now, self.plan.within));
        self.stage = Stage::Opening;
        let (width, height) = self.plan.viewport;
        let open = Ask::Open {
            width,
            height,
            scale: self.plan.scale,
        };
        asked(&mut self.wire, &open, out);
    }

    /// The page the run is at failed for `reason`, and left.
    fn fail(&mut self, now: Timestamp, reason: Reason, out: &mut Vec<Effect>) {
        if let Some(url) = self.plan.urls.get(self.at) {
            out.push(Effect::Failed(Failed {
                index: self.at,
                url: url.clone(),
                reason,
            }));
        }
        self.leave(now, out);
    }

    /// The tab closed, and the next page begun.
    fn leave(&mut self, now: Timestamp, out: &mut Vec<Effect>) {
        asked(&mut self.wire, &Ask::Close, out);
        self.held = None;
        self.at = self.at.saturating_add(1);
        self.begin(now, out);
    }

    /// The measuring function called.
    fn measure(&mut self, out: &mut Vec<Effect>) {
        self.stage = Stage::Measuring;
        let measure = Ask::Measure {
            marker: &self.plan.marker,
            most: self.plan.most_elements,
        };
        asked(&mut self.wire, &measure, out);
    }

    /// What was asked last is done: the tab is open, or the page loaded.
    fn done(&mut self, now: Timestamp, out: &mut Vec<Effect>) {
        if self.stage == Stage::Opening
            && let Some(url) = self.plan.urls.get(self.at)
        {
            self.stage = Stage::Loading;
            let load = Ask::Load {
                url: url.as_str(),
                wait: self.plan.wait,
            };
            asked(&mut self.wire, &load, out);
        } else if self.plan.settle.is_zero() {
            self.measure(out);
        } else {
            self.stage = Stage::Settling(later(now, self.plan.settle));
        }
    }

    /// What was asked last is done, and answers with `text`: a measure, or
    /// a capture.
    fn answered(&mut self, now: Timestamp, text: &str, out: &mut Vec<Effect>) {
        if self.stage == Stage::Measuring
            && let Some(url) = self.plan.urls.get(self.at)
        {
            let (most, limits) = (self.plan.most_elements, self.plan.limits);
            let read = measured(self.at, url, text, most, limits);
            self.capture(now, read, out);
            return;
        }
        let Some(shot) = png(text) else {
            self.fail(now, Reason::BadImage, out);
            return;
        };
        let at = match self.stage {
            Stage::Element(at) => Some(at),
            _ => None,
        };
        if let Some(page) = self.held.as_mut() {
            page.shoot(at, shot);
        }
        self.shoot(now, at.map_or(0, |at| at.saturating_add(1)), out);
    }

    /// The whole of the page that was `read` captured, or the page failed
    /// for the reason what it wrote was not read.
    fn capture(&mut self, now: Timestamp, read: Result<Page, Reason>, out: &mut Vec<Effect>) {
        match read {
            Ok(page) => {
                self.stage = Stage::Whole;
                asked(&mut self.wire, &Ask::Capture(page.whole()), out);
                self.held = Some(page);
            }
            Err(reason) => self.fail(now, reason, out),
        }
    }

    /// The next element from `from` on captured, or the page handed over
    /// where every one is.
    fn shoot(&mut self, now: Timestamp, from: usize, out: &mut Vec<Effect>) {
        if let Some((at, rect)) = self.held.as_ref().and_then(|page| page.next(from)) {
            self.stage = Stage::Element(at);
            asked(&mut self.wire, &Ask::Capture(rect), out);
        } else {
            out.extend(self.held.take().map(Effect::Page));
            self.leave(now, out);
        }
    }
}

#[cfg(test)]
mod tests;
