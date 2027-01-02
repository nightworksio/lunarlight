//! That a program may hold an open socket in a future its runtime moves
//! between threads. Each test compiles for a future that is `Send` alone.

use lunarlight_socket::{
    DynWebSockets, Handshake, Received, SocketError, WebSocket as _, WebSockets,
};
use lunarlight_testkit::{ScriptedWebSocket, ScriptedWebSockets, answered, sendable};

const PLACE: &str = "wss://chat.example";

/// A session over whichever sockets it is handed, as a program writes one:
/// it holds the open socket over every wait.
async fn session<S: WebSockets + ?Sized>(sockets: &S) -> Result<Received, SocketError> {
    let mut socket = sockets.open(Handshake::new(PLACE)).await?;
    socket.ping().await?;
    let received = socket.receive().await?;
    socket.close(1000).await;
    Ok(received)
}

fn scripted() -> ScriptedWebSockets {
    let socket = ScriptedWebSocket::default().pings(true);
    ScriptedWebSockets::default().opening(PLACE, socket.receives(Received::Heard))
}

#[test]
fn a_future_that_holds_an_open_socket_is_send() {
    let sockets = scripted();
    let heard = answered(sendable(session(&sockets))).unwrap();
    assert!(matches!(heard, Ok(Received::Heard)));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_future_over_sockets_chosen_at_run_time_is_send() {
    let sockets = scripted();
    let chosen: Box<dyn DynWebSockets + '_> = Box::new(&sockets);
    let heard = answered(sendable(session(&*chosen))).unwrap();
    assert!(matches!(heard, Ok(Received::Heard)));
    assert_eq!(sockets.finish(), Ok(()));
}
