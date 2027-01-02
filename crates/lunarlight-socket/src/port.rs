//! The ports a connection is made through, and each as a trait object.

use lunarlight_secret::SecretText;

use crate::dial::Dial;
use crate::error::SocketError;
use crate::handshake::Handshake;
use crate::received::Received;

lunarlight_port::port! {
    /// What makes connections.
    ///
    /// A plain trait whose method returns a `Send` future, with no runtime
    /// named, so one implementation serves a threaded server, a Worker and a
    /// test alike (ADR-0002). Whatever stands between a component and the
    /// network is one of these too, around another: a policy, a recorder.
    ///
    /// An implementation keeps what the dial says of itself. Where it is held
    /// to [`addresses`](Dial::addresses) it looks no name up, and connects to
    /// one of them or to nothing; TLS checks the certificate for the dial's
    /// host all the same, and sends that name, never an address, as the
    /// server's name. One that cannot hold a connection to addresses refuses
    /// such a dial. The connection it answers with keeps the contract of
    /// [`Stream`].
    ///
    /// A reference to a dialer, a `Box` of one and an `Arc` of one are each
    /// a dialer.
    pub trait Dialer: Sync {
        /// A connection to where `dial` says, secured as it says, within the
        /// time its maker allows a connection to open.
        ///
        /// # Errors
        ///
        /// Where it may not be made, could not be, or broke off while TLS
        /// was agreed, as the error's kind says.
        fn dial(&self, dial: Dial) -> impl Future<Output = Result<Box<dyn DynStream>, SocketError>> + Send => dial_boxed;
    }

    /// [`Dialer`] as a trait object: every `Dialer` is one.
    ///
    /// The same port with the future boxed, for the caller that chooses how
    /// it connects at run time. A `dyn DynDialer` is a [`Dialer`] again.
    pub trait DynDialer;
}

lunarlight_port::port! {
    /// One connection: bytes both ways, and TLS turned on in place.
    ///
    /// Every implementation keeps four promises, which a protocol spoken over
    /// it relies on:
    ///
    /// - **A read is cancel-safe.** A read given up on before it answers,
    ///   because its caller's deadline came first, loses nothing: the next
    ///   read is answered with what it would have been. That is how a
    ///   protocol waits by its own clock.
    /// - **Nothing is read ahead.** It holds no byte it received and has not
    ///   handed out, so [`start_tls`](Self::start_tls) refuses where any is
    ///   waiting: what an attacker sent before the upgrade would otherwise be
    ///   read as if it came over TLS.
    /// - **A secret goes out only through the write.** What is written is
    ///   exposed there and nowhere else, and where the connection is not yet
    ///   secured a policy may refuse it, as [`Guarded`](crate::Guarded) does.
    /// - **Its words hold no secret.** A reason it fails with passes through
    ///   [`SocketError::new`], which takes out what reads as a credential.
    pub trait Stream: Send {
        /// The next bytes received, into `buffer`, and how many; 0 where the
        /// other side closed the connection, or `buffer` is empty.
        ///
        /// # Errors
        ///
        /// Where the connection broke off.
        fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, SocketError>> + Send => read_boxed;

        /// Sends `text`, each secret in it as its value.
        ///
        /// # Errors
        ///
        /// Where the connection broke off, or what stands in front of it
        /// refused to write a secret over it before it is secured.
        fn write(&mut self, text: SecretText) -> impl Future<Output = Result<(), SocketError>> + Send => write_boxed;

        /// TLS in place, the certificate checked for the dial's host.
        ///
        /// # Errors
        ///
        /// Where it is secured already, more was received than was read,
        /// or TLS could not be agreed.
        fn start_tls(&mut self) -> impl Future<Output = Result<(), SocketError>> + Send => start_tls_boxed;

        /// Whether it is secured with TLS now.
        fn secured(&self) -> bool => secured_erased;

        /// Ends it: TLS's own close where it is secured, and then the
        /// connection. Nothing is said of how that went, since nothing is
        /// left to do about it.
        fn close(&mut self) -> impl Future<Output = ()> + Send => close_boxed;
    }

    /// [`Stream`] as a trait object, which is how a [`Dialer`] hands one
    /// over: every `Stream` is one, and a `dyn DynStream` is a [`Stream`]
    /// again.
    pub trait DynStream;
}

lunarlight_port::port! {
    /// What opens WebSockets.
    ///
    /// An implementation keeps what the handshake says of itself, as a
    /// [`Dialer`] keeps a dial: it connects to none but the
    /// [`addresses`](Handshake::addresses) where they are given, follows no
    /// redirect, since the next host was not checked, and reads no message
    /// longer than [`most`](Handshake::most). The socket it answers with keeps
    /// the contract of [`WebSocket`].
    ///
    /// A reference to one, a `Box` of one and an `Arc` of one are each one.
    pub trait WebSockets: Sync {
        /// A WebSocket opened as `handshake` says, within the time its maker
        /// allows a connection to open.
        ///
        /// # Errors
        ///
        /// Where it may not be opened, could not be, or the other side
        /// answered the handshake with anything but its acceptance; a
        /// redirect is refused, with its status in the reason.
        fn open(&self, handshake: Handshake) -> impl Future<Output = Result<Box<dyn DynWebSocket>, SocketError>> + Send => open_boxed;
    }

    /// [`WebSockets`] as a trait object: every `WebSockets` is one.
    pub trait DynWebSockets;
}

lunarlight_port::port! {
    /// One WebSocket: messages both ways, pings, and a close with a code.
    ///
    /// It keeps a [`Stream`]'s promises: a receive is cancel-safe, a secret
    /// goes out only through a send, and its words hold none. A ping from the
    /// other side is answered by the socket itself, and is received as
    /// [`Received::Heard`], as a pong is, so a protocol judges silence by its
    /// own clock. A message longer than the handshake allowed closes it with
    /// `1009`, and is received as that close.
    ///
    /// Once it is over, every receive answers a close: with the code it
    /// closed with first, whichever side closed it, or none where it broke off.
    pub trait WebSocket: Send {
        /// Sends `text` as a text message, each secret in it as its value.
        ///
        /// A send given up on before it is done may still arrive, so the same
        /// message sent again may come twice.
        ///
        /// # Errors
        ///
        /// Where the socket is closed or broke off.
        fn send(&mut self, text: SecretText) -> impl Future<Output = Result<(), SocketError>> + Send => send_boxed;

        /// Sends `bytes` as a binary message.
        ///
        /// # Errors
        ///
        /// Where the socket is closed or broke off.
        fn send_binary(&mut self, bytes: Vec<u8>) -> impl Future<Output = Result<(), SocketError>> + Send => send_binary_boxed;

        /// What arrived next.
        ///
        /// # Errors
        ///
        /// Where the socket broke off without a close.
        fn receive(&mut self) -> impl Future<Output = Result<Received, SocketError>> + Send => receive_boxed;

        /// Sends a ping, and answers whether it could: a host whose sockets
        /// have no pings to send, as a Worker's have not, answers `false`,
        /// and the caller judges silence by what the protocol itself says.
        ///
        /// # Errors
        ///
        /// Where the socket is closed or broke off.
        fn ping(&mut self) -> impl Future<Output = Result<bool, SocketError>> + Send => ping_boxed;

        /// Closes it with `code`, as RFC 6455 numbers a close: `1000` where
        /// all is done, or one the protocol gives a meaning of its own.
        /// Nothing is said of how that went.
        fn close(&mut self, code: u16) -> impl Future<Output = ()> + Send => close_boxed;
    }

    /// [`WebSocket`] as a trait object, which is how [`WebSockets`] hands
    /// one over: every `WebSocket` is one, and a `dyn DynWebSocket` is a
    /// [`WebSocket`] again.
    ///
    /// `Send` is a bound of the trait, so a `Box<dyn DynWebSocket>` is
    /// `Send` as it is written, with no `+ Send` beside it: a future that
    /// holds an open socket moves between threads as the port's own do. An
    /// adapter whose host's socket is not `Send` wraps it before it is one.
    pub trait DynWebSocket;
}
