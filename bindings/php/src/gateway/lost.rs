//! `Lunarlight\Gateway\Lost`, why a session lost a connection and waits
//! before it connects again, of a `LostKind`, and `Limits`, how much of a
//! frame a session reads.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use crate::failure;
use crate::http::HttpError;
use crate::number::{limit, whole};
use crate::thrown::never_made;

/// Why a session lost a connection, or did not have the one it asked for,
/// by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Gateway\\LostKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LostKind {
    /// The socket could not be opened: a driver that opens it says so.
    #[php(value = "unopened")]
    Unopened,
    /// The socket broke off: a driver that holds it says so.
    #[php(value = "broke_off")]
    BrokeOff,
    /// The connection ended, with the close code `$code` where it had one.
    /// A session is told only that a connection ended, so it says this for
    /// a socket that could not be opened or broke off too.
    #[php(value = "closed")]
    Closed,
    /// The socket said nothing, and nothing either once it was pinged.
    #[php(value = "silent")]
    Silent,
    /// The platform did not greet the connection in time.
    #[php(value = "ungreeted")]
    Ungreeted,
    /// Discord did not acknowledge a beat before the next was due.
    #[php(value = "unacknowledged")]
    Unacknowledged,
    /// The platform asked the session to connect again: Discord's opcode 7,
    /// or Slack's `disconnect`.
    #[php(value = "asked")]
    Asked,
    /// Discord said the session is invalid, its opcode 9.
    #[php(value = "invalid")]
    Invalid,
    /// The request for a Slack connection went unanswered, as `$unanswered`
    /// says.
    #[php(value = "unanswered")]
    Unanswered,
    /// Slack answered the request for a connection with no address, with
    /// `$status`, and the error code `$said` where it named one as a short
    /// word.
    #[php(value = "unaddressed")]
    Unaddressed,
}

/// Why a session lost a connection, or did not have the one it asked for,
/// and waits before it connects again: a session that only waits says
/// nothing a person can act on. It shows nothing that reads as a
/// credential: an `HttpError` holds its URL without its query, and Slack's
/// error code is a short word.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Lost")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Lost {
    kind: LostKind,
    cause: lunarlight_gateway::Lost,
}

#[php_impl]
impl Lost {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Why.
    #[php(getter)]
    pub fn get_kind(&self) -> LostKind {
        self.kind
    }

    /// The close code the connection ended with, where it ended with one.
    #[php(getter)]
    pub fn get_code(&self) -> Option<i64> {
        self.cause.code().map(i64::from)
    }

    /// The status Slack answered the request for a connection with, where
    /// it named no address.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        let lunarlight_gateway::Lost::Unaddressed { status, .. } = self.cause else {
            return None;
        };
        Some(i64::from(status))
    }

    /// The error code Slack named, where it named no address and named one
    /// as a short word.
    #[php(getter)]
    pub fn get_said(&self) -> Option<String> {
        let lunarlight_gateway::Lost::Unaddressed { said, .. } = &self.cause else {
            return None;
        };
        said.as_ref().map(|said| said.as_str().to_owned())
    }

    /// What the socket or the request came to, where that was the cause.
    ///
    /// # Errors
    ///
    /// Memory for the object.
    #[php(getter)]
    pub fn get_unanswered(&self) -> Result<Option<Zval>, PhpException> {
        let error = self.cause.unanswered().cloned();
        error.map(HttpError::object).transpose()
    }
}

impl Lost {
    /// `cause`, as PHP holds it.
    ///
    /// # Errors
    ///
    /// An `Error` that names a kind PHP has no case for yet, which no build
    /// of the extension's own crate makes: it is made before it is known to
    /// be needed, as a closure for it would be code no loss runs.
    pub(super) fn of(cause: lunarlight_gateway::Lost) -> Result<Self, PhpException> {
        let unknown = failure::uncased(cause.kind());
        let kind = LostKind::try_from(cause.kind()).or(Err(unknown))?;
        Ok(Self { kind, cause })
    }
}

/// The most a session reads of one frame it receives: 4 MiB, nested 128
/// deep, unless the limits say otherwise. A caller that holds a connection
/// to a larger guild than most raises them. Each setting answers new
/// limits.
#[php_class]
#[php(name = "Lunarlight\\Gateway\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(pub(super) lunarlight_gateway::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a frame that are read unless the limits say
    /// otherwise.
    const MOST_BYTES: usize = lunarlight_gateway::Limits::new().most_bytes();

    /// How deep a frame is read unless the limits say otherwise.
    const MOST_DEPTH: usize = lunarlight_gateway::Limits::new().most_depth();

    /// The session's own limits, each its `MOST_` constant.
    pub fn __construct() -> Self {
        Self(lunarlight_gateway::Limits::new())
    }

    /// The same limits, reading at most `bytes` bytes of a frame.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading a frame at most `depth` deep.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.depth(limit(depth)?)))
    }

    /// The most bytes of a frame that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// How deep a frame is read.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }
}
