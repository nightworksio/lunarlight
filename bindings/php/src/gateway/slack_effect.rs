//! `Lunarlight\Gateway\Slack\Effect`, what the caller does next as a
//! session tells it, of an `Act`, and `Envelope`, one delivery Slack made.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_gateway::slack;

use super::{GatewayError, Lost, ms};
use crate::failure;
use crate::http::Request;
use crate::number::whole;
use crate::secret::SecretText;
use crate::thrown::never_made;

/// What the caller does next, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Gateway\\Slack\\Act")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlackAct {
    /// Send the request `request()`, and hand what it came to to
    /// `answered()`.
    #[php(value = "open")]
    Open,
    /// Open a WebSocket at `address()`, as the connection `$link`.
    #[php(value = "connect")]
    Connect,
    /// Send the text frame `frame()` over the connection `$link`.
    #[php(value = "send")]
    Send,
    /// Close the connection `$link` with `$code`. The session does not wait
    /// to be told it closed.
    #[php(value = "close")]
    Close,
    /// Slack greeted a connection, ready to deliver, saying it holds
    /// `$connections` where it said.
    #[php(value = "hello")]
    Hello,
    /// Slack delivered `$envelope`, which the caller acknowledges.
    #[php(value = "envelope")]
    Envelope,
    /// The connection `$link` was lost, or the one asked for was not had
    /// where it is `null`, as `$lost` says, and the session asks again once
    /// `$wait` is over: when `deadline()` names.
    #[php(value = "lost")]
    Lost,
    /// The session stopped, as `$error` says, and asking again cannot help.
    #[php(value = "stop")]
    Stop,
}

/// One delivery Slack made, which the caller acknowledges by its id within
/// three seconds, or Slack delivers it again. The payload is the JSON Slack
/// wrote, as it wrote it, and holds whatever the delivery carries, a
/// `response_url` that answers as the app among it, so it is a method and
/// no printing shows it.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Slack\\Envelope")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Envelope(slack::Envelope);

#[php_impl]
impl Envelope {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The id the acknowledgement names.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.0.id().to_owned()
    }

    /// What it delivers, such as `events_api`, `slash_commands` or
    /// `interactive`.
    #[php(getter)]
    pub fn get_kind(&self) -> String {
        self.0.kind().to_owned()
    }

    /// Whether the acknowledgement may carry a payload, as an answer to a
    /// slash command or an interaction.
    #[php(getter)]
    pub fn get_accepts_response_payload(&self) -> bool {
        self.0.accepts_response_payload()
    }

    /// How many times Slack delivered it before, unacknowledged.
    #[php(getter)]
    pub fn get_retry_attempt(&self) -> i64 {
        whole(self.0.retry_attempt())
    }

    /// Why Slack delivered it again, where it did.
    #[php(getter)]
    pub fn get_retry_reason(&self) -> Option<String> {
        self.0.retry_reason().map(str::to_owned)
    }

    /// What it carries, the JSON Slack wrote.
    pub fn payload(&self) -> String {
        self.0.payload().to_owned()
    }
}

/// What the caller does next, as a session tells it, by its `$act`: each
/// property is `null` but for the acts it belongs to. The request carries
/// the app-level token, an address its ticket and a frame what it
/// acknowledges, so each is a method.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Slack\\Effect")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct SlackEffect {
    act: SlackAct,
    effect: slack::Effect,
}

#[php_impl]
impl SlackEffect {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// What to do.
    #[php(getter)]
    pub fn get_act(&self) -> SlackAct {
        self.act
    }

    /// The connection to connect, send over or close, or that was lost.
    #[php(getter)]
    pub fn get_link(&self) -> Option<i64> {
        let link = match &self.effect {
            slack::Effect::Connect { link, .. }
            | slack::Effect::Send { link, .. }
            | slack::Effect::Close { link, .. } => Some(*link),
            slack::Effect::Lost { link, .. } => *link,
            _ => None,
        };
        link.map(|link| whole(link.get()))
    }

    /// The code to close the connection with.
    #[php(getter)]
    pub fn get_code(&self) -> Option<i64> {
        let slack::Effect::Close { code, .. } = self.effect else {
            return None;
        };
        Some(i64::from(code))
    }

    /// How many connections the app holds, this one among them, where
    /// Slack said as it greeted one.
    #[php(getter)]
    pub fn get_connections(&self) -> Option<i64> {
        let slack::Effect::Hello { connections } = self.effect else {
            return None;
        };
        connections.map(whole)
    }

    /// The envelope Slack delivered.
    #[php(getter)]
    pub fn get_envelope(&self) -> Option<Envelope> {
        let slack::Effect::Envelope(envelope) = &self.effect else {
            return None;
        };
        Some(Envelope(envelope.clone()))
    }

    /// Why the connection was lost, or was not had.
    ///
    /// # Errors
    ///
    /// As `Lost` is made.
    #[php(getter)]
    pub fn get_lost(&self) -> Result<Option<Lost>, PhpException> {
        let slack::Effect::Lost { cause, .. } = &self.effect else {
            return Ok(None);
        };
        Lost::of(cause.clone()).map(Some)
    }

    /// How long the session waits before it asks again, in milliseconds.
    #[php(getter)]
    pub fn get_wait(&self) -> Option<i64> {
        let slack::Effect::Lost { wait, .. } = self.effect else {
            return None;
        };
        Some(ms(wait))
    }

    /// Why the session stopped.
    ///
    /// # Errors
    ///
    /// Memory for the error.
    #[php(getter)]
    pub fn get_error(&self) -> Result<Option<Zval>, PhpException> {
        let slack::Effect::Stop(error) = &self.effect else {
            return Ok(None);
        };
        GatewayError::object(error.clone()).map(Some)
    }

    /// The request that asks Slack for a connection, with the app-level
    /// token as its bearer.
    pub fn request(&self) -> Option<Request> {
        let slack::Effect::Open(request) = &self.effect else {
            return None;
        };
        Some(Request(Some(request.clone())))
    }

    /// Where to open a WebSocket, its query holding a ticket.
    pub fn address(&self) -> Option<SecretText> {
        let slack::Effect::Connect { address, .. } = &self.effect else {
            return None;
        };
        Some(SecretText(address.clone()))
    }

    /// The text frame to send.
    pub fn frame(&self) -> Option<SecretText> {
        let slack::Effect::Send { frame, .. } = &self.effect else {
            return None;
        };
        Some(SecretText(frame.clone()))
    }
}

impl SlackEffect {
    /// Each of `effects`, in its order, as PHP holds it.
    ///
    /// # Errors
    ///
    /// An `Error` that names an act PHP has no case for yet, which no build
    /// of the extension's own crate makes: it is made before it is known to
    /// be needed, as a closure for it would be code no effect runs.
    pub(super) fn all(effects: Vec<slack::Effect>) -> Result<Vec<Self>, PhpException> {
        effects
            .into_iter()
            .map(|effect| {
                let unknown = failure::uncased(effect.act());
                let act = SlackAct::try_from(effect.act()).or(Err(unknown))?;
                Ok(Self { act, effect })
            })
            .collect()
    }
}
