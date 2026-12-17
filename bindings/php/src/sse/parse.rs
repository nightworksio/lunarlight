//! `Lunarlight\Sse\Parser`, the `Event`s it dispatches, and the `Limits`
//! it reads within.

use std::mem;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Reconnect, SseError};
use crate::number::{limit, whole};
use crate::thrown::made_by_factories;

/// What a parser holds at most, in bytes of the stream: the bytes of one
/// line, its end not counted, the bytes of one event's data, and the bytes
/// it holds at once. A stream is written by someone else and may never
/// end, and past a limit it is refused and read no further.
#[php_class]
#[php(name = "Lunarlight\\Sse\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_sse::Limits);

#[php_impl]
impl Limits {
    /// The parser's own limits: sixteen MiB in one line and in one event's
    /// data, and thirty-two held at once, so an event of megabytes arrives,
    /// and a stream that never ends a line is refused long before it fills
    /// the memory of a small host.
    pub fn __construct() -> Self {
        Self(lunarlight_sse::Limits::new())
    }

    /// The same limits, with at most `line` bytes in one line, its end not
    /// counted.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `line` is below 0.
    pub fn line(&self, line: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.line(limit(line)?)))
    }

    /// The same limits, with at most `event` bytes of data in one event,
    /// its lines joined with `\n`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `event` is below 0.
    pub fn event(&self, event: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.event(limit(event)?)))
    }

    /// The same limits, holding at most `held` bytes at once: the line
    /// being read and the data and name of the event being gathered.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `held` is below 0.
    pub fn held(&self, held: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.held(limit(held)?)))
    }

    /// The most bytes a line may have.
    pub fn most_line(&self) -> i64 {
        whole(self.0.most_line())
    }

    /// The most bytes an event's data may have.
    pub fn most_event(&self) -> i64 {
        whole(self.0.most_event())
    }

    /// The most bytes held at once.
    pub fn most_held(&self) -> i64 {
        whole(self.0.most_held())
    }
}

/// One event as the stream dispatched it: its name and the last event id
/// when it was dispatched, which it shows, and its data, which it does not,
/// as a server may put a token in it. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Sse\\Event")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Event {
    name: String,
    data: String,
    id: Option<String>,
}

#[php_impl]
impl Event {
    /// The event's name: what its last `event` field said, or `message`
    /// where none did or it said nothing.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// The last event id when it was dispatched, which an `id` field of
    /// this event or of any before it set; `null` where none did, or the
    /// last set it to nothing.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.id.clone()
    }

    /// The event's data: each of its `data` lines, joined with `\n`.
    pub fn data(&self) -> String {
        self.data.clone()
    }
}

impl Event {
    /// The crate's event, as PHP holds it.
    fn of(event: &lunarlight_sse::Event) -> Self {
        Self {
            name: event.name().to_owned(),
            data: event.data().to_owned(),
            id: event.id().map(str::to_owned),
        }
    }
}

/// Reads the bytes of one connection's stream, in whatever chunks they
/// arrive, into events, as the crate's parser does: any split of the same
/// bytes gives the same events, the same reconnection and the same refusal.
/// When the stream ends, an event that no blank line completed is dropped,
/// as the standard says.
#[php_class]
#[php(name = "Lunarlight\\Sse\\Parser")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Parser {
    parser: lunarlight_sse::Parser,
    /// The events the last refused chunk completed before the place it
    /// was refused, which its `feed()` could not answer.
    before: Vec<Event>,
}

#[php_impl]
impl Parser {
    /// A parser within `limits`, the parser's own where they are left out,
    /// for a first connection, or for one that resumes from `reconnect`:
    /// an event with no `id` of its own carries the id the last connection
    /// dispatched, as a browser's `EventSource` gives it.
    pub fn __construct(limits: Option<&Limits>, reconnect: Option<&Reconnect>) -> Self {
        let limits = limits.map_or_else(lunarlight_sse::Limits::new, |limits| limits.0);
        let parser = match reconnect {
            Some(reconnect) => lunarlight_sse::Parser::resuming(limits, reconnect.held()),
            None => lunarlight_sse::Parser::new(limits),
        };
        Self {
            parser,
            before: Vec::new(),
        }
    }

    /// Reads `chunk`, the next bytes of the stream, and answers each event
    /// it completes, in order.
    ///
    /// # Errors
    ///
    /// An `SseError` where the stream passes one of the limits. The events
    /// the chunk completed before that place are handed by
    /// `beforeRefusal()`, and nothing after it is read: each later call
    /// throws the same refusal.
    #[php(sensitive(chunk))]
    pub fn feed(&mut self, chunk: BinarySlice<u8>) -> Result<Vec<Event>, PhpException> {
        let mut events = Vec::new();
        let fed = self.parser.feed(chunk.into(), &mut events);
        let events = events.iter().map(Event::of).collect();
        match fed {
            Ok(()) => Ok(events),
            Err(refused) => {
                self.before = events;
                Err(SseError::thrown(refused))
            }
        }
    }

    /// The events the chunk last refused completed before the place it was
    /// refused, which its `feed()` threw rather than answered; each is
    /// handed once, and none where no chunk was refused.
    pub fn before_refusal(&mut self) -> Vec<Event> {
        mem::take(&mut self.before)
    }

    /// What the next connection needs: the last event id dispatched and the
    /// wait asked for, as they are now.
    pub fn reconnect(&self) -> Reconnect {
        Reconnect::of(self.parser.reconnect())
    }

    /// The stream has ended: an event that no blank line completed is
    /// dropped, and what the next connection needs is handed back.
    pub fn finish(&self) -> Reconnect {
        self.reconnect()
    }
}
