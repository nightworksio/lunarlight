//! What the suite's application holds a connection open for.

use lunarlight_secret::SecretText;
use lunarlight_socket::{Received, WebSocket as _};
use lunarlight_sse::Frame;

use crate::{EventStream, Events, Upgrade, Upgraded};

/// Three events, and its end.
pub(super) async fn ticks(stream: EventStream) -> Events {
    stream.produced(1, |publisher| async move {
        for tick in ["one", "two", "three"] {
            // A client that went is sent nothing more, which ends this too.
            publisher.send(&Frame::message(tick)).await.ok();
        }
    })
}

/// Each text said back, until the client closes the socket.
pub(super) async fn talk(upgrade: Upgrade) -> Upgraded {
    upgrade.on(|mut socket| async move {
        while let Ok(Received::Text(text)) = socket.receive().await {
            // Of a client that went, the next receive tells.
            socket.send(SecretText::plain(text)).await.ok();
        }
    })
}
