//! What a homeserver pushes to an application service: a transaction of
//! events, of which the messages that start with a command's prefix are
//! read (<https://spec.matrix.org/latest/application-service-api/#put_matrixappv1transactionstxnid>).
//! Matrix has no buttons: a member presses one by giving its command.

use jiff::Timestamp;
use lunarlight_json::{Itemised, Limits, Node, Options, Toward, Value};

use super::rules::Word;
use super::{
    Command, CommandRules, Context, Inbox, Interaction, MOST_DELIVERY_BYTES, MOST_DELIVERY_DEPTH,
    Reply, Taking, To, user_id,
};
use crate::answer::shaped;
use crate::history::{at, list_at, text_at};
use crate::request::MATRIX_MESSAGE;
use crate::target::room_id;
use crate::vendor::Vendor;
use crate::write::{MATRIX_REPLACE, MATRIX_THREAD};

/// The most bytes of an event, as Matrix bounds one
/// (<https://spec.matrix.org/latest/client-server-api/#size-limits>).
pub(super) const MOST_EVENT_BYTES: usize = 65_536;
/// The most bytes of a Matrix transaction that is read, 16 MiB, unless the
/// inbox's [`CommandRules`] say another number. A homeserver
/// names no bound of one, and sends one that is refused again as it was, so
/// one too long to read would stop every command for good.
///
/// Synapse sends up to 100 events at once
/// (`MAX_PERSISTENT_EVENTS_PER_TRANSACTION`), each at most 65,536 bytes: some
/// 6.25 MiB. A state event comes with the content it replaced beside it, as
/// long again, which makes 12.5 MiB, and the rest is for what a homeserver
/// says of each event and for what it sends beside them.
pub const MOST_TRANSACTION_BYTES: usize = 16 * 1024 * 1024;
/// The kind of message a member writes as text.
const TEXT: &str = "m.text";

/// Whose messages are the inbox's own, and give no command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Own {
    /// The user of this id.
    Id(String),
    /// The user of this localpart, whatever its server is named: every
    /// user of that localpart is passed over, so that one of another
    /// server gives no command either.
    Local(String),
}

impl Own {
    /// Whether `sender`, a user's id, is the inbox's own.
    pub(super) fn sent(&self, sender: &str) -> bool {
        match self {
            Self::Id(id) => sender == id,
            Self::Local(local) => sender
                .strip_prefix('@')
                .and_then(|rest| rest.split_once(':'))
                .is_some_and(|(named, _)| named == local),
        }
    }

    /// Its id, where the whole of it is known.
    pub(super) fn id(&self) -> Option<&str> {
        match self {
            Self::Id(id) => Some(id),
            Self::Local(_) => None,
        }
    }
}

impl Inbox {
    /// The most bytes of a delivery it reads: [`MOST_TRANSACTION_BYTES`]
    /// from a homeserver, or what its
    /// [`CommandRules`](super::CommandRules) say, and [`MOST_DELIVERY_BYTES`] from any other service.
    /// What stands in front of the application, a proxy or its host's own
    /// bound of a body, has to let as many through.
    ///
    /// A homeserver presents its token in a header, so the token is checked
    /// before any of a body that long is read: `lunarlight_webhook::verify`
    /// over no body at all refuses a stranger's. What it answers vouches for
    /// no delivery, and the body, once read, is verified as any is.
    ///
    /// ```
    /// use lunarlight_chat::{Inbox, MOST_TRANSACTION_BYTES, Vouched};
    /// # use lunarlight_clock::Clock;
    /// # use lunarlight_crypto_rustcrypto::RustCrypto;
    /// # use lunarlight_http::Headers;
    /// # use lunarlight_secret::Secret;
    /// # use lunarlight_testkit::{StoppedClock, answered};
    /// use lunarlight_webhook::{Keys, vendors::MATRIX_APPSERVICE, verify};
    /// # let crypto = RustCrypto::verifying();
    /// # let clock = StoppedClock::at("2027-01-15T08:00:00Z".parse()?);
    /// # let headers = Headers::received([("Authorization", "Bearer hs-token")]);
    /// # let stranger = Headers::received([("Authorization", "Bearer guessed")]);
    /// # let body = br#"{"events":[]}"#;
    ///
    /// let inbox = Inbox::matrix("!deploy", "@bot:example.org")?;
    /// assert_eq!(inbox.most_bytes(), MOST_TRANSACTION_BYTES);
    /// let keys = Keys::from(Secret::new("hs-token".to_owned()));
    ///
    /// // The headers are there, and none of the body is read.
    /// let token = verify(&crypto, &MATRIX_APPSERVICE, &headers, b"", &keys, &clock);
    /// let token = answered(token)??;
    /// # let guessed = verify(&crypto, &MATRIX_APPSERVICE, &stranger, b"", &keys, &clock);
    /// # assert!(answered(guessed)?.is_err());
    /// assert!(inbox.read(Vouched::Delivery(&token), body).is_err());
    ///
    /// // The token is the homeserver's, so its body is read, and verified.
    /// let verified = verify(&crypto, &MATRIX_APPSERVICE, &headers, body, &keys, &clock);
    /// let verified = answered(verified)??;
    /// assert!(inbox.read(Vouched::Delivery(&verified), body)?.is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn most_bytes(&self) -> usize {
        match self.taking {
            Taking::Matrix { rules, .. } => rules.most_transaction(),
            Taking::Slack { .. } | Taking::Discord { .. } | Taking::Teams { .. } => {
                MOST_DELIVERY_BYTES
            }
        }
    }
}

/// The commands of the transaction `body`: each text message that starts
/// with the word `prefix`, sent by anyone but `own`, in the order they were
/// sent. An edit is passed over, so a command is not given again by
/// correcting a typo in it. An event that cannot be read is
/// [`Interaction::Unreadable`] in its place. None where it is no transaction,
/// or longer than `rules` say.
pub(super) fn read(
    prefix: &str,
    own: &Own,
    rules: CommandRules,
    body: &[u8],
) -> Option<Vec<Interaction>> {
    let events = itemised(body, rules.most_transaction(), &[Toward::Named("events")])?;
    let word = rules.word(prefix);
    let outer = events.outer().ok()?;
    let said = list_at(&outer.root(), "events")?
        .filter_map(|event| said(word, own, None, &events, &event))
        .collect();
    Some(said)
}

/// `body`, of at most `most` bytes, read event by event of the lists `way`
/// leads to. A homeserver bounds the bytes of an event and not its depth,
/// and sends a transaction it has no answer to again, so one that nests deep
/// takes itself alone out of what is read. None where the body is longer, or
/// is not JSON around its events.
pub(super) fn itemised<'b>(
    body: &'b [u8],
    most: usize,
    way: &[Toward<'_>],
) -> Option<Itemised<'b>> {
    let limits = Limits::default().bytes(most).depth(MOST_DELIVERY_DEPTH);
    Itemised::of(body, &Options::new().limits(limits), way, &[]).ok()
}

/// What `event`, one of a list of `events`, says: the command it gives in the
/// room `room`, or in the one it names where the list is of many, and
/// [`Interaction::Unreadable`] where it cannot be read.
pub(super) fn said(
    word: Word<'_>,
    own: &Own,
    room: Option<&str>,
    events: &Itemised<'_>,
    event: &Node<'_>,
) -> Option<Interaction> {
    let Some(read) = events.item(event).and_then(|item| item.read().ok()) else {
        return Some(Interaction::Unreadable);
    };
    let event = read.root();
    let room = room.or_else(|| text_at(&event, "room_id"))?;
    command(word, own, room, &event)
}

/// The command the event `event` in the room `room` gives, where it is
/// one.
fn command(word: Word<'_>, own: &Own, room: &str, event: &Node<'_>) -> Option<Interaction> {
    if text_at(event, "type") != Some(MATRIX_MESSAGE) {
        return None;
    }
    let sender = text_at(event, "sender").filter(|sender| user_id(sender) && !own.sent(sender))?;
    let room = Some(room).filter(|room| room_id(room))?;
    let id = text_at(event, "event_id").filter(|id| shaped(Vendor::Matrix, id))?;
    let content = at(event, "content")?;
    if text_at(&content, "msgtype") != Some(TEXT) {
        return None;
    }
    let relation = at(&content, "m.relates_to");
    let kind = relation
        .as_ref()
        .and_then(|relation| text_at(relation, "rel_type"));
    if kind == Some(MATRIX_REPLACE) {
        return None;
    }
    let rest = word.rest(text_at(&content, "body")?)?;
    let thread = relation
        .as_ref()
        .filter(|_| kind == Some(MATRIX_THREAD))
        .and_then(|relation| text_at(relation, "event_id"))
        .filter(|root| shaped(Vendor::Matrix, root));
    // A message in a thread names the thread's latest as the message it
    // replies to, falling back for a client that shows no threads, and
    // that replies to nothing
    // (<https://spec.matrix.org/latest/client-server-api/#fallback-for-unthreaded-clients>).
    let falling_back = relation
        .as_ref()
        .and_then(|relation| at(relation, "is_falling_back"))
        .is_some_and(|flag| matches!(flag.value(), Value::Bool(true)));
    let replies_to = relation
        .as_ref()
        .and_then(|relation| at(relation, "m.in_reply_to"))
        .and_then(|replied| text_at(&replied, "event_id"))
        .filter(|replied| shaped(Vendor::Matrix, replied))
        .filter(|_| !(thread.is_some() && falling_back));
    let received = at(event, "origin_server_ts").and_then(|written| match written.value() {
        Value::Number(millis) => millis.parse::<i64>().ok(),
        _ => None,
    });
    Some(Interaction::Command(Command {
        name: Some(word.prefix().to_owned()),
        text: rest.trim().to_owned(),
        options: Vec::new(),
        place: room.to_owned(),
        user: sender.to_owned(),
        reply: Reply {
            to: To::Matrix {
                room: room.to_owned(),
                event: id.to_owned(),
                thread: thread.map(ToOwned::to_owned),
            },
        },
        context: Context::default(),
        replies_to: replies_to.map(ToOwned::to_owned),
        thread: thread.map(ToOwned::to_owned),
        at: received.and_then(|millis| Timestamp::from_millisecond(millis).ok()),
    }))
}
