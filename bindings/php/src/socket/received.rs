//! `Lunarlight\Socket\Received` and its kind: what a WebSocket received
//! next, as the extension's socket answers it.

use ext_php_rs::binary::Binary;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use zeroize::Zeroizing;

use crate::http::refusal::{Kind, kinds};
use crate::number::whole;
use crate::thrown::made_by_factories;

kinds!(
    /// What a WebSocket received.
    ReceivedKind = "Lunarlight\\Socket\\ReceivedKind", default Text, [
        /// A text message, whole.
        Text = "Text": "text",
        /// A binary message, whole.
        Binary = "Binary": "binary",
        /// A ping or a pong: the other side is there. A ping is answered by
        /// the socket itself.
        Heard = "Heard": "heard",
        /// The socket was closed. Nothing more is received.
        Closed = "Closed": "closed",
    ]
);

/// What a WebSocket received next: a message, whole, a sign that the other
/// side is there, or the close that ends it.
///
/// A message may carry another service's token, so what it carried is
/// behind `data()`, wiped when the object is let go, and a dump shows its
/// length alone.
#[php_class]
#[php(name = "Lunarlight\\Socket\\Received")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Received {
    kind: ReceivedKind,
    data: Zeroizing<Vec<u8>>,
    code: Option<u16>,
}

#[php_impl]
impl Received {
    /// What it is.
    #[php(getter)]
    pub fn get_kind(&self) -> ReceivedKind {
        self.kind
    }

    /// The code the close carried, or `null` where it carried none or it
    /// is no close.
    #[php(getter)]
    pub fn get_code(&self) -> Option<i64> {
        self.code.map(i64::from)
    }

    /// How many bytes the message carried, and 0 where it is none.
    #[php(getter)]
    pub fn get_length(&self) -> i64 {
        whole(self.data.len())
    }

    /// What the message carried: a text's UTF-8 or a binary message's
    /// bytes, and nothing where it is no message.
    pub fn data(&self) -> Binary<u8> {
        Binary::from(self.data.to_vec())
    }

    /// What a dump shows: its kind, its length and a close's code.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("kind", self.kind.value())?;
        shown.insert("length", self.get_length())?;
        shown.insert("code", self.get_code())?;
        Ok(shown)
    }
}

#[cfg(feature = "egress-tokio")]
impl Received {
    /// What the crate's socket answered. A kind the crate may add is held
    /// as a close: this extension reads nothing of it.
    pub(crate) fn of(received: lunarlight_socket::Received) -> Self {
        use lunarlight_socket::Received as Crate;
        let kind = match received {
            Crate::Text(_) => ReceivedKind::Text,
            Crate::Binary(_) => ReceivedKind::Binary,
            Crate::Heard => ReceivedKind::Heard,
            _ => ReceivedKind::Closed,
        };
        let code = match received {
            Crate::Closed(code) => code,
            _ => None,
        };
        let data = match received {
            Crate::Text(text) => Zeroizing::new(text.into_bytes()),
            Crate::Binary(bytes) => Zeroizing::new(bytes),
            _ => Zeroizing::default(),
        };
        Self { kind, data, code }
    }
}
