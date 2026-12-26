//! One parameter of a route's path, by a type that names it, so that a
//! route whose template does not name it is refused before it is served.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use lunarlight_http::percent::decode_text;

use crate::extract::{Extract, read};
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::wiring::{Need, Wiring};

/// A parameter of a route's path, as a type of the application's: the
/// name a template gives it, and what its value is read as.
///
/// A handler takes it as a [`Param`], so a route whose template does not
/// name it is refused as the application starts, and not as the first
/// request asks for it.
pub trait Parameter {
    /// The parameter's name, as the template writes it between braces.
    const NAME: &str;

    /// What its value is read as.
    type Value: FromStr;
}

/// The value of the one parameter of the route's path that `P` names,
/// decoded as [`Path`](crate::Path) decodes one and read as its type.
///
/// A value that does not decode to text refuses the request as
/// [`Refusal::Parameter`], and one that is not a [`Parameter::Value`] as
/// [`Refusal::Unreadable`].
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_moth::{App, Param, Parameter, Runs};
///
/// /// The note a path names.
/// struct NoteId;
///
/// impl Parameter for NoteId {
///     const NAME: &str = "id";
///     type Value = u32;
/// }
///
/// async fn show(Param(id): Param<NoteId>) -> String {
///     format!("note {id}")
/// }
///
/// let app = App::new(()).get("/notes/{id}", show)?;
/// let request = http::Request::get("/notes/7").body(Vec::<u8>::new())?;
/// let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
///     return Err("the handler answers at once".into());
/// };
/// assert_eq!(response.body(), b"note 7");
///
/// let misnamed = App::new(()).get("/notes/{note}", show)?;
/// let Poll::Ready(Err(refused)) = lunarlight_port::poll_once(misnamed.start(Runs::nothing())) else {
///     return Err("the template does not name what the handler takes".into());
/// };
/// assert_eq!(
///     refused.to_string(),
///     "the application lacks what its routes take: \
///      GET /notes/{note} takes the path's `id`, which its template does not name"
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Param<P: Parameter>(pub P::Value);

/// The parameter's name alone: a value of a path may be a token.
impl<P: Parameter> fmt::Debug for Param<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Param").field(&P::NAME).finish()
    }
}

impl<C, P: Parameter> Extract<C> for Param<P> {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Need::parameter(P::NAME))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let written = incoming.value(P::NAME).ok_or_else(|| Refusal::Unwired {
            need: Need::parameter(P::NAME),
        })?;
        let value = decode_text(written).map_err(|_| Refusal::Parameter {
            name: P::NAME.to_owned(),
        })?;
        read(P::NAME, &value).map(Self)
    }
}

#[cfg(test)]
mod tests;
