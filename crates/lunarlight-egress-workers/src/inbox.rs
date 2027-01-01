//! What a WebSocket received and was not yet asked for.
//!
//! A Worker's socket hands each message over as an event, as it arrives,
//! whether or not anybody receives it. The events land here, and a receive
//! takes them in turn: one given up on before it answers takes nothing, so
//! the next is answered with what it would have been. The queue is held to
//! the handshake's bound in all, since nothing slows the other side down.

use std::collections::VecDeque;
use std::task::{Context, Poll, Waker};

use lunarlight_socket::Received;
use zeroize::Zeroizing;

use crate::rules::ended;

/// The code a socket closes with when it is handed more than it takes.
pub(crate) const TOO_BIG: u16 = 1009;

/// How a close the platform reports is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It is not: the socket ended before, or it ended without a close.
    Unanswered,
    /// With a close that carries this code, or none where the close it
    /// answers carried none.
    Close(Option<u16>),
}

/// How the socket ends, once it does.
#[derive(Debug, PartialEq, Eq)]
enum End {
    /// It has not.
    Open,
    /// It was closed, by the other side or past the bound, with the code
    /// the close carried; this is received next, once what came before is.
    Closed(Option<u16>),
    /// It broke off, for this reason, which is received next.
    Broke(String),
    /// Its end was received, or it was closed here: every receive answers
    /// that it is closed, with the code it closed with, or none where it
    /// broke off.
    Over(Option<u16>),
}

/// A message that waits to be received, in a buffer that is wiped where
/// it is dropped unreceived: it may carry another service's token.
#[derive(Debug)]
enum Held {
    Text(Zeroizing<String>),
    Binary(Zeroizing<Vec<u8>>),
}

impl Held {
    /// How many bytes it holds.
    fn length(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Binary(bytes) => bytes.len(),
        }
    }

    /// The message, handed out: what it is handed to holds it from here.
    fn received(self) -> Received {
        match self {
            Self::Text(mut text) => Received::Text(std::mem::take(&mut *text)),
            Self::Binary(mut bytes) => Received::Binary(std::mem::take(&mut *bytes)),
        }
    }
}

/// The messages waiting to be received, and how the socket ends.
#[derive(Debug)]
pub(crate) struct Inbox {
    waiting: VecDeque<Held>,
    held: usize,
    most: usize,
    end: End,
    waker: Option<Waker>,
}

impl Inbox {
    /// An empty queue that holds up to `most` bytes of messages in all.
    pub(crate) const fn new(most: usize) -> Self {
        Self {
            waiting: VecDeque::new(),
            held: 0,
            most,
            end: End::Open,
            waker: None,
        }
    }

    /// Whether a message of at least `bytes` may still be taken, so that one
    /// that may not is never copied to be measured.
    pub(crate) fn fits(&self, bytes: usize) -> bool {
        self.end == End::Open && bytes <= self.most.saturating_sub(self.held)
    }

    /// A text message that arrived, kept to be received; or, where it is
    /// past the bound, wiped, and the code the socket is to close with now.
    pub(crate) fn text(&mut self, text: String) -> Option<u16> {
        self.kept(Held::Text(Zeroizing::new(text)))
    }

    /// A binary message that arrived, kept as [`text`](Self::text) keeps
    /// one.
    pub(crate) fn bytes(&mut self, bytes: Vec<u8>) -> Option<u16> {
        self.kept(Held::Binary(Zeroizing::new(bytes)))
    }

    fn kept(&mut self, message: Held) -> Option<u16> {
        if !self.fits(message.length()) {
            return self.too_big();
        }
        self.held = self.held.saturating_add(message.length());
        self.waiting.push_back(message);
        self.wake();
        None
    }

    /// A message arrived that is past the bound and was not copied: the code
    /// the socket is to close with now, where it is still open.
    pub(crate) fn too_big(&mut self) -> Option<u16> {
        if self.end != End::Open {
            return None;
        }
        self.end = End::Closed(Some(TOO_BIG));
        self.wake();
        Some(TOO_BIG)
    }

    /// The platform said the socket closed with `code`: how that is
    /// answered, which is with the same code where the other side sent a
    /// close and nothing ended the socket before.
    pub(crate) fn closed(&mut self, code: u16) -> Answer {
        if self.end != End::Open {
            return Answer::Unanswered;
        }
        let (end, answer) = match ended(code) {
            Ok(code) => (End::Closed(code), Answer::Close(code)),
            Err(why) => (End::Broke(why.to_owned()), Answer::Unanswered),
        };
        self.end = end;
        self.wake();
        answer
    }

    /// The socket broke off, as `why` says, where nothing ended it before.
    pub(crate) fn broke(&mut self, why: String) {
        if self.end == End::Open {
            self.end = End::Broke(why);
            self.wake();
        }
    }

    /// The socket was closed here with `code`: what waits is wiped, and every
    /// receive answers that it is closed, with the code it closed with first.
    pub(crate) fn over(&mut self, code: u16) {
        self.waiting.clear();
        self.held = 0;
        self.end = End::Over(match self.end {
            End::Open => Some(code),
            End::Closed(first) | End::Over(first) => first,
            End::Broke(_) => None,
        });
        self.wake();
    }

    /// What is received next: a message that waits, else how the socket
    /// ended, else nothing yet, and the receive is woken when there is.
    pub(crate) fn receive(&mut self, context: &Context<'_>) -> Poll<Result<Received, String>> {
        if let Some(message) = self.waiting.pop_front() {
            self.held = self.held.saturating_sub(message.length());
            return Poll::Ready(Ok(message.received()));
        }
        match &mut self.end {
            End::Open => {
                self.waker = Some(context.waker().clone());
                Poll::Pending
            }
            End::Broke(why) => {
                let why = std::mem::take(why);
                self.end = End::Over(None);
                Poll::Ready(Err(why))
            }
            End::Closed(code) | End::Over(code) => {
                let code = *code;
                self.end = End::Over(code);
                Poll::Ready(Ok(Received::Closed(code)))
            }
        }
    }

    fn wake(&mut self) {
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::Counted;

    use super::*;

    fn text(text: &str) -> Received {
        Received::Text(text.to_owned())
    }

    fn owned(text: &str) -> String {
        text.to_owned()
    }

    fn next(inbox: &mut Inbox) -> Poll<Result<Received, String>> {
        inbox.receive(&Context::from_waker(Waker::noop()))
    }

    #[test]
    fn messages_are_received_in_turn_and_a_receive_waits_for_the_next() {
        let mut inbox = Inbox::new(64);
        assert_eq!(next(&mut inbox), Poll::Pending);
        assert_eq!(inbox.text(owned("one")), None);
        assert_eq!(inbox.bytes(vec![1, 2]), None);
        assert_eq!(next(&mut inbox), Poll::Ready(Ok(text("one"))));
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Ok(Received::Binary(vec![1, 2])))
        );
        assert_eq!(next(&mut inbox), Poll::Pending);
        assert_eq!(inbox.held, 0);
    }

    #[test]
    fn a_receive_waiting_is_woken_by_each_thing_that_ends_its_wait() {
        let (woken, waker) = Counted::waker();
        let context = Context::from_waker(&waker);
        let mut inbox = Inbox::new(64);
        let waits = |inbox: &mut Inbox| assert_eq!(inbox.receive(&context), Poll::Pending);
        waits(&mut inbox);
        inbox.text(owned("a"));
        assert_eq!(woken.woken(), 1);
        inbox.text(owned("b"));
        assert_eq!(woken.woken(), 1, "no waker was left");
        let mut inbox = Inbox::new(64);
        waits(&mut inbox);
        inbox.closed(1000);
        let mut broken = Inbox::new(64);
        waits(&mut broken);
        broken.broke("gone".to_owned());
        let mut over = Inbox::new(64);
        waits(&mut over);
        over.over(1000);
        let mut long = Inbox::new(1);
        waits(&mut long);
        long.too_big();
        assert_eq!(woken.woken(), 5);
    }

    #[test]
    fn a_close_is_received_after_what_came_before_it_and_at_every_receive_after() {
        let mut inbox = Inbox::new(64);
        inbox.text(owned("last"));
        assert_eq!(inbox.closed(4000), Answer::Close(Some(4000)));
        assert_eq!(
            inbox.closed(1000),
            Answer::Unanswered,
            "only the first end counts"
        );
        inbox.text(owned("after"));
        assert_eq!(next(&mut inbox), Poll::Ready(Ok(text("last"))));
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Ok(Received::Closed(Some(4000))))
        );
        inbox.over(1000);
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Ok(Received::Closed(Some(4000)))),
            "the code it closed with first"
        );
    }

    #[test]
    fn a_close_with_no_code_is_answered_with_none_and_one_with_no_close_is_not_answered() {
        let mut inbox = Inbox::new(64);
        assert_eq!(inbox.closed(1005), Answer::Close(None));
        assert_eq!(next(&mut inbox), Poll::Ready(Ok(Received::Closed(None))));
        let mut inbox = Inbox::new(64);
        assert_eq!(inbox.closed(1006), Answer::Unanswered);
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Err("it ended without a close".to_owned()))
        );
        assert_eq!(next(&mut inbox), Poll::Ready(Ok(Received::Closed(None))));
    }

    #[test]
    fn a_break_is_received_once_and_after_any_other_end_is_not() {
        let mut inbox = Inbox::new(64);
        inbox.broke("it broke off".to_owned());
        inbox.broke("again".to_owned());
        assert_eq!(inbox.closed(1000), Answer::Unanswered);
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Err("it broke off".to_owned()))
        );
        assert_eq!(next(&mut inbox), Poll::Ready(Ok(Received::Closed(None))));
        let mut inbox = Inbox::new(64);
        inbox.closed(1000);
        inbox.broke("late".to_owned());
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Ok(Received::Closed(Some(1000))))
        );
    }

    #[test]
    fn a_message_longer_than_the_bound_closes_with_1009_after_what_came_before() {
        let mut inbox = Inbox::new(4);
        assert!(inbox.fits(4));
        assert!(!inbox.fits(5));
        assert_eq!(inbox.text(owned("ab")), None);
        assert!(inbox.fits(2));
        assert!(!inbox.fits(3));
        assert_eq!(inbox.text(owned("abcde")), Some(1009));
        assert_eq!(inbox.text(owned("a")), None, "nothing is taken after");
        assert!(!inbox.fits(0));
        assert_eq!(inbox.too_big(), None, "it closed once");
        assert_eq!(
            inbox.closed(1009),
            Answer::Unanswered,
            "the echo is not answered"
        );
        assert_eq!(next(&mut inbox), Poll::Ready(Ok(text("ab"))));
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Ok(Received::Closed(Some(1009))))
        );
        let mut unread = Inbox::new(1);
        unread.too_big();
        unread.over(1000);
        assert_eq!(
            next(&mut unread),
            Poll::Ready(Ok(Received::Closed(Some(1009)))),
            "closed here before its end was received"
        );
    }

    #[test]
    fn what_waits_is_held_to_the_bound_in_all_and_frees_its_room_as_it_is_received() {
        let mut inbox = Inbox::new(4);
        assert_eq!(inbox.text(owned("ab")), None);
        assert_eq!(inbox.bytes(vec![1, 2]), None);
        assert_eq!(inbox.held, 4);
        assert_eq!(next(&mut inbox), Poll::Ready(Ok(text("ab"))));
        assert_eq!(inbox.held, 2);
        assert_eq!(inbox.text(owned("cd")), None);
        assert_eq!(inbox.text(owned("e")), Some(1009));
        let mut uncopied = Inbox::new(4);
        assert_eq!(uncopied.too_big(), Some(1009));
        assert_eq!(
            next(&mut uncopied),
            Poll::Ready(Ok(Received::Closed(Some(1009))))
        );
    }

    #[test]
    fn a_socket_closed_here_drops_what_waits_and_answers_closed() {
        let mut inbox = Inbox::new(64);
        inbox.text(owned("unread"));
        inbox.over(4001);
        assert_eq!(inbox.held, 0);
        assert!(inbox.waiting.is_empty());
        assert_eq!(inbox.closed(1000), Answer::Unanswered);
        assert_eq!(
            next(&mut inbox),
            Poll::Ready(Ok(Received::Closed(Some(4001))))
        );
        let mut broken = Inbox::new(64);
        broken.broke("gone".to_owned());
        broken.over(1000);
        assert_eq!(next(&mut broken), Poll::Ready(Ok(Received::Closed(None))));
    }

    #[test]
    fn a_message_is_handed_out_whole_and_its_buffer_left_empty() {
        let mut held = Held::Text(Zeroizing::new(owned("tok-4f9a")));
        assert_eq!(held.length(), 8);
        if let Held::Text(text) = &mut held {
            text.push('!');
        }
        assert_eq!(held.received(), text("tok-4f9a!"));
        let bytes = Held::Binary(Zeroizing::new(vec![7, 7]));
        assert_eq!(bytes.length(), 2);
        assert_eq!(bytes.received(), Received::Binary(vec![7, 7]));
    }
}
