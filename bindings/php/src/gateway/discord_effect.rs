//! `Lunarlight\Gateway\Discord\Effect`, what the caller does next as a
//! session tells it, of an `Act`, and `Dispatch`, an event Discord
//! dispatched.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_gateway::discord;

use super::{GatewayError, Lost, ms};
use crate::failure;
use crate::number::whole;
use crate::secret::SecretText;
use crate::thrown::never_made;

/// What the caller does next, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Gateway\\Discord\\Act")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscordAct {
    /// Open a WebSocket at `$url`, and hand what it receives to
    /// `received()` and its end to `closed()`.
    #[php(value = "connect")]
    Connect,
    /// Send the text frame `frame()`.
    #[php(value = "send")]
    Send,
    /// Close the WebSocket with `$code`. The session does not wait to be
    /// told it closed.
    #[php(value = "close")]
    Close,
    /// Discord dispatched `$dispatch`.
    #[php(value = "dispatch")]
    Dispatch,
    /// The connection was lost, as `$lost` says, and the session connects
    /// again once `$wait` is over: when `deadline()` names.
    #[php(value = "lost")]
    Lost,
    /// The session stopped, as `$error` says, and reconnecting cannot help.
    #[php(value = "stop")]
    Stop,
}

/// An event Discord dispatched: its name, its sequence number and its data.
/// `READY` and `RESUMED` say the session was taken up. The data is the JSON
/// Discord wrote, as it wrote it, and holds whatever the event carries, an
/// interaction's token among it, so it is a method and no printing shows
/// it.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Discord\\Dispatch")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Dispatch(discord::Dispatch);

#[php_impl]
impl Dispatch {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The event's name, such as `MESSAGE_CREATE`.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().to_owned()
    }

    /// Its sequence number, where Discord gave one.
    #[php(getter)]
    pub fn get_sequence(&self) -> Option<i64> {
        self.0.sequence().map(whole)
    }

    /// Its data, the JSON Discord wrote.
    pub fn data(&self) -> String {
        self.0.data().to_owned()
    }
}

/// What the caller does next, as a session tells it, by its `$act`: each
/// property is `null` but for the act it belongs to. A frame to send may
/// carry the token, so it is a method, and a `SecretText`.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Discord\\Effect")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct DiscordEffect {
    act: DiscordAct,
    effect: discord::Effect,
}

#[php_impl]
impl DiscordEffect {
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
    pub fn get_act(&self) -> DiscordAct {
        self.act
    }

    /// Where to open a WebSocket.
    #[php(getter)]
    pub fn get_url(&self) -> Option<String> {
        let discord::Effect::Connect(url) = &self.effect else {
            return None;
        };
        Some(url.clone())
    }

    /// The code to close the WebSocket with.
    #[php(getter)]
    pub fn get_code(&self) -> Option<i64> {
        let discord::Effect::Close(code) = self.effect else {
            return None;
        };
        Some(i64::from(code))
    }

    /// The event Discord dispatched.
    #[php(getter)]
    pub fn get_dispatch(&self) -> Option<Dispatch> {
        let discord::Effect::Dispatch(dispatch) = &self.effect else {
            return None;
        };
        Some(Dispatch(dispatch.clone()))
    }

    /// Why the connection was lost.
    ///
    /// # Errors
    ///
    /// As `Lost` is made.
    #[php(getter)]
    pub fn get_lost(&self) -> Result<Option<Lost>, PhpException> {
        let discord::Effect::Lost { cause, .. } = &self.effect else {
            return Ok(None);
        };
        Lost::of(cause.clone()).map(Some)
    }

    /// How long the session waits before it connects again, in
    /// milliseconds.
    #[php(getter)]
    pub fn get_wait(&self) -> Option<i64> {
        let discord::Effect::Lost { wait, .. } = self.effect else {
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
        let discord::Effect::Stop(error) = &self.effect else {
            return Ok(None);
        };
        GatewayError::object(error.clone()).map(Some)
    }

    /// The text frame to send, which an identification and a resumption
    /// carry the token in.
    pub fn frame(&self) -> Option<SecretText> {
        let discord::Effect::Send(frame) = &self.effect else {
            return None;
        };
        Some(SecretText(frame.clone()))
    }
}

impl DiscordEffect {
    /// Each of `effects`, in its order, as PHP holds it.
    ///
    /// # Errors
    ///
    /// An `Error` that names an act PHP has no case for yet, which no build
    /// of the extension's own crate makes: it is made before it is known to
    /// be needed, as a closure for it would be code no effect runs.
    pub(super) fn all(effects: Vec<discord::Effect>) -> Result<Vec<Self>, PhpException> {
        effects
            .into_iter()
            .map(|effect| {
                let unknown = failure::uncased(effect.act());
                let act = DiscordAct::try_from(effect.act()).or(Err(unknown))?;
                Ok(Self { act, effect })
            })
            .collect()
    }
}
