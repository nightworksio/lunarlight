//! A bot's session on a platform's gateway, served beside the application
//! until the process stops.
//!
//! A process that serves an application over HTTP and holds a bot's
//! session runs the two side by side, and stops both on the one signal:
//!
//! ```no_run
//! # use lunarlight_clock::SystemClock;
//! # use lunarlight_gateway::Flow;
//! # use lunarlight_gateway::discord::{self, Dispatch, Identify, Session, Settings};
//! # use lunarlight_moth::App;
//! # use lunarlight_moth_tokio::gateway::serve_discord;
//! # #[cfg(feature = "host")]
//! # use lunarlight_moth_tokio::{Config, Host, TokioTimer};
//! # use lunarlight_rand::SystemRandom;
//! # use lunarlight_secret::{EnvSecrets, Secret};
//! # struct Bot;
//! # impl discord::Handler for Bot {
//! #     async fn dispatched(&self, _dispatch: Dispatch) -> Flow {
//! #         Flow::On
//! #     }
//! # }
//! # #[cfg(not(feature = "host"))]
//! # fn main() {}
//! # #[cfg(feature = "host")]
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let config = Config::from_secrets(&EnvSecrets::from_env()).await?;
//! # let host = Host::open(config).await?;
//! # let app = App::new(());
//! # let token = Secret::new(std::env::var("DISCORD_TOKEN")?);
//! # let identify = Identify::new(1 << 9);
//! # let session = Session::new(token, identify, Settings::new(), SystemRandom);
//! let stop = lunarlight_stop_tokio::signalled()?;
//! let driven = discord::Driven::new(session, host.sockets(), SystemClock, TokioTimer);
//! let (served, kept) = tokio::join!(host.serve(app), serve_discord(driven, &Bot, stop));
//! # served?;
//! # let _next = kept?;
//! # Ok(())
//! # }
//! ```
//!
//! The application's own stop is `Host::serve`'s, which listens for the
//! signals too, so each hears them.

use std::future::Future;

use lunarlight_clock::{Clock, Timer};
use lunarlight_gateway::{Error, discord, slack};
use lunarlight_http::Http;
use lunarlight_port::{Raced, first};
use lunarlight_rand::Random;
use lunarlight_socket::WebSockets;

/// Serves a Discord bot's session to `handler` until `stop` is done or the
/// handler answers `Flow::Stop`, and then suspends it: the socket is closed
/// with the code that keeps the session on Discord's side, and what another
/// session takes it up from is answered, where Discord took it up.
///
/// A process that keeps the answer, as it keeps the token, starts its next
/// session with `discord::Session::resume_from`, and is handed what was
/// dispatched while it was down. A wait for the next frame is given up on
/// without loss, so a stop that comes while the session waits loses
/// nothing; one that comes while the handler works cuts that work short.
///
/// # Errors
///
/// Where the session stopped, as `discord::Driven::next` says: reconnecting
/// cannot help, and there is nothing to keep.
pub async fn serve_discord<R, W, C, T, H>(
    mut driven: discord::Driven<R, W, C, T>,
    handler: &H,
    stop: impl Future<Output = ()>,
) -> Result<Option<discord::Resumable>, Error>
where
    R: Random,
    W: WebSockets,
    C: Clock,
    T: Timer,
    H: discord::Handler,
{
    if let Raced::One(Err(stopped)) = first(driven.serve(handler), stop).await {
        return Err(stopped);
    }
    Ok(driven.suspend().await)
}

/// Serves a Slack app's session to `handler` until `stop` is done or the
/// handler answers `Flow::Stop`, and then ends it: every socket it holds is
/// closed. Slack keeps nothing of a connection once it is gone, and the
/// next process asks for an address afresh.
///
/// An envelope the handler was working on when `stop` came is not
/// acknowledged, and Slack delivers it again.
///
/// # Errors
///
/// Where the session stopped, as `slack::Driven::next` says: Slack refused
/// the token, or Socket Mode is off.
pub async fn serve_slack<R, W, H, C, T, K>(
    mut driven: slack::Driven<R, W, H, C, T>,
    handler: &K,
    stop: impl Future<Output = ()>,
) -> Result<(), Error>
where
    R: Random,
    W: WebSockets,
    H: Http,
    C: Clock,
    T: Timer,
    K: slack::Handler,
{
    if let Raced::One(Err(stopped)) = first(driven.serve(handler), stop).await {
        return Err(stopped);
    }
    driven.stop().await;
    Ok(())
}

#[cfg(test)]
mod tests;
