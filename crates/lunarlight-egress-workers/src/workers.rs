//! Connections made with a Worker's `connect()` and `fetch`.

use std::fmt;
use std::future::Future;

use js_sys::{Function, Object, Reflect};
use lunarlight_egress::{Egress, NoResolver, Policy, Timeout, Unkept, timer_millis};
use lunarlight_http::{HttpError, UnansweredKind, UnconnectedKind};
use lunarlight_port::{Raced, first};
use lunarlight_socket::{Dial, Dialer, DynStream, DynWebSocket, Guarded, Handshake, WebSockets};
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast as _, JsValue};

use crate::js::{Socket, Wait, awaited, said};
use crate::rules::{transport, undialable};
use crate::socket;
use crate::stream::WorkersStream;

/// Connections in the Worker this runs in: a `Dialer` over `connect()`,
/// and `WebSockets` over `fetch`.
///
/// It is made by [`client`] alone, behind the policy: a Worker connects
/// wherever a name leads, and there is nothing on a connection it could be
/// held to but what the policy judged of the name as it is written. A
/// clone connects through the same function, as each session an object
/// begins does.
#[derive(Clone)]
pub struct Workers {
    connect: SendWrapper<Function>,
    within: Timeout,
}

/// Connections that are made where `policy` allows, as far as a Worker
/// can keep it, with `connect`, the function of that name the module
/// `cloudflare:sockets` exports.
///
/// `Policy::STANDARD.outward(Outward::NamesUnchecked)` is the one for
/// places anybody else may choose. A name that leads inward is not caught under it, and
/// the platform refuses some places by itself.
///
/// # Errors
///
/// When the policy asks what a Worker cannot keep, as [`Unkept`] says. The
/// standard policy does, because it has names checked.
pub fn client(policy: Policy, connect: Function) -> Result<Egress<Workers, NoResolver>, Unkept> {
    let workers = Workers {
        connect: SendWrapper::new(connect),
        within: policy.connect,
    };
    Egress::hosted(workers, policy)
}

impl Workers {
    /// How long a connection may take to open, in the milliseconds a
    /// JavaScript timer takes, rounded up, as long as one goes where it is
    /// longer.
    fn within(&self) -> i32 {
        timer_millis(self.within)
    }
}

impl Dialer for Workers {
    /// The future is made and awaited on one thread, which in a Worker is
    /// the only one there is. That makes it `Send`, as the port asks,
    /// although the JavaScript values in it are not.
    fn dial(
        &self,
        dial: Dial,
    ) -> impl Future<Output = Result<Box<dyn DynStream>, HttpError>> + Send {
        let connect = Function::clone(&self.connect);
        let within = self.within();
        SendWrapper::new(async move { dialed(&connect, dial, within).await })
    }
}

/// A stream to where `dial` says, opened within `within` milliseconds.
async fn dialed(
    connect: &Function,
    dial: Dial,
    within: i32,
) -> Result<Box<dyn DynStream>, HttpError> {
    let place = dial.place();
    let failed = |unanswered, why: &str| HttpError::new(unanswered, &place, why);
    // `Egress` asks this too, and a dial made without it is held to its
    // secrets' hosts all the same, as a handshake is.
    if let Some(refused) = dial.misdirects() {
        return Err(HttpError::misdirecting(&place, refused));
    }
    if let Some(why) = undialable(&dial) {
        return Err(failed(UnansweredKind::Refused, why));
    }
    let options = Object::new();
    for (name, value) in [
        ("secureTransport", JsValue::from(transport(&dial))),
        ("allowHalfOpen", JsValue::FALSE),
    ] {
        Reflect::set(&options, &name.into(), &value).map_err(|thrown| {
            failed(
                UnansweredKind::Refused,
                &said(&thrown, "it cannot be asked for"),
            )
        })?;
    }
    // The place is a host and a port, an IPv6 address in brackets, as
    // `connect()` reads an address written as one text; it holds no secret.
    let address = JsValue::from(place.expose().as_str());
    // What the platform throws at once is a place it does not connect to.
    let socket: Socket = connect
        .call2(&JsValue::UNDEFINED, &address, &options)
        .map_err(|thrown| {
            let why = said(&thrown, "it may not be connected to");
            failed(UnansweredKind::Refused, &why)
        })?
        .unchecked_into();
    match first(awaited(&socket.opened()), Wait::new(within)).await {
        Raced::One(Ok(_)) => {}
        Raced::One(Err(thrown)) => {
            let why = said(&thrown, "it could not be connected to");
            return Err(failed(UnansweredKind::Unconnected, &why));
        }
        Raced::Other(()) => {
            let _ = socket.close();
            return Err(HttpError::unconnecting(
                &place,
                UnconnectedKind::TimedOut,
                Policy::CONNECT_PASSED,
            ));
        }
    }
    let stream = WorkersStream::new(socket, &dial, within)?;
    // The rule `Egress` holds every stream to, held here as well, so a
    // stream made without it keeps it too.
    Ok(Box::new(Guarded::stream(stream, &dial)))
}

impl WebSockets for Workers {
    /// `Send` as a dial's future is, and for the same reason.
    fn open(
        &self,
        handshake: Handshake,
    ) -> impl Future<Output = Result<Box<dyn DynWebSocket>, HttpError>> + Send {
        let within = self.within();
        SendWrapper::new(async move {
            let socket = socket::open(&handshake, within).await?;
            let guarded: Box<dyn DynWebSocket> = Box::new(Guarded::socket(socket, &handshake));
            Ok(guarded)
        })
    }
}

/// How long a connection may take to open, and nothing of the function it
/// is made with.
impl fmt::Debug for Workers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workers")
            .field("connect", &self.within)
            .finish_non_exhaustive()
    }
}
