//! A session a service opens, kept and carried on every request, and opened
//! again once the service refuses a request for it.
//!
//! A service that is not asked with a credential on every request opens a
//! session instead, in one of two ways. Some are signed in to by a request
//! of their own, and answer it with a cookie or a token that later
//! requests carry, until it expires and a request is refused with `401`:
//! the client signs in once more and sends the request again. Others hand
//! the session in a header of the answer that refuses a request for want
//! of it, a `409` that names a new session id: the client keeps it and
//! sends the request again carrying it. A [`Session`] keeps either, with
//! every cookie the service sets in its [`Jar`], and [`signed`] wraps a
//! [`Flow`] so that each request it asks for carries the session, and one
//! refused for it is sent once more after the session is opened again. It
//! sends nothing itself, so it runs on any client, as any flow does.
//!
//! A session signed in to again is a new one. The cookies the sign-in
//! before it set are let go from the jar first, so the new sign-in does not
//! carry the id the service refused, and a service that keeps the id a
//! sign-in arrives with cannot bind the new sign-in to it: whoever learnt
//! that id, or planted it, holds nothing. Every cookie that then rides as
//! the session is one the new sign-in set.
//!
//! [`signed`]: Session::signed

use std::fmt;

use lunarlight_clock::Clock;
use lunarlight_secret::SecretText;

use crate::cookie::SetCookie;
use crate::error::HttpError;
use crate::flow::{Flow, Step};
use crate::jar::Jar;
use crate::request::Request;
use crate::response::Response;
use crate::shared::Shared;

/// The status a service refuses a request with where the session it
/// carried was signed in to and is no longer good: RFC 9110's `401
/// Unauthorized` (section 15.5.2).
pub const SIGNED_OUT: u16 = 401;

/// The status a service refuses a request with where it hands a new
/// session in a header of the answer: `409 Conflict` (RFC 9110, section
/// 15.5.10), which says the request's state is not the service's.
pub const HANDED: u16 = 409;

/// What reads the session from the answer that opens it, where it is not
/// in a header of its own: a token in the body of a sign-in's answer,
/// written as the header that carries it is sent, or nothing where the
/// answer holds none.
///
/// A function and not a closure, so a session stays `Send` and `Sync` and
/// is shared by every flow that asks the service.
pub type Reader = fn(&Response) -> Option<SecretText>;

/// How a session rides on each request.
#[derive(Clone, Copy)]
enum Carrying {
    /// In the cookies the jar keeps.
    Cookies,
    /// In the header named, read from the same header of the answer that
    /// opens it.
    Header,
    /// In the header named, read from the answer that opens it by the
    /// reader.
    Read(Reader),
}

/// How the session is opened, and opened again.
enum Opening {
    /// A request of its own signs in, before the first request and once a
    /// request is refused.
    SignIn(Request),
    /// The answer that refuses a request hands it.
    Handed,
}

/// What a session holds of the service's beside the cookies the jar keeps.
#[derive(Default)]
struct Held {
    /// The session carried in a header, where it is carried in one.
    token: Option<SecretText>,
    /// Whether it was opened and not refused since: a session signed in to
    /// is opened before a request is sent where it is not.
    open: bool,
    /// Counts each time it was opened, so a flow refused for a session that
    /// another flow opened again in the meantime sends its request again
    /// carrying that one, and does not open it once more. Only told equal
    /// or not, so it wraps.
    opened: u64,
    /// The cookies the sign-in that opened it set, which the jar kept: the
    /// session's id, let go when it is signed in to again.
    signed: Vec<SetCookie>,
}

/// A session with one service, kept for every request sent to it: the
/// cookies its answers set, in a [`Jar`], and the token it opened where the
/// session rides in a header, and how it is opened again.
///
/// Each method takes `&self`, so one session is shared by every flow that
/// asks the service, and one opened by any of them is carried by all.
/// Its `Debug` says how the session is opened and carried, and shows no
/// cookie and no token.
pub struct Session<C> {
    jar: Jar<C>,
    opening: Opening,
    carrying: Carrying,
    /// The header the session rides in, where it rides in one.
    header: String,
    refused: u16,
    held: Shared<Held>,
}

impl<C> fmt::Debug for Session<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let opening = match self.opening {
            Opening::SignIn(_) => "sign in",
            Opening::Handed => "handed",
        };
        let carried = match self.carrying {
            Carrying::Cookies => "cookies",
            Carrying::Header | Carrying::Read(_) => self.header.as_str(),
        };
        f.debug_struct("Session")
            .field("opening", &opening)
            .field("carried", &carried)
            .field("refused", &self.refused)
            .field("open", &self.held.lock().open)
            .field("jar", &self.jar)
            .finish_non_exhaustive()
    }
}

impl<C: Clock> Session<C> {
    /// A session signed in to by `sign_in`, a request sent before the first
    /// request and again once one is refused with [`SIGNED_OUT`], carried
    /// in the cookies its answer sets, which `jar` keeps.
    ///
    /// The request is the caller's, and carries whatever signs in: a
    /// form's body sealed with the password, or an `Authorization` header.
    #[must_use]
    pub fn signing_in(jar: Jar<C>, sign_in: Request) -> Self {
        Self {
            jar,
            opening: Opening::SignIn(sign_in),
            carrying: Carrying::Cookies,
            header: String::new(),
            refused: SIGNED_OUT,
            held: Shared::default(),
        }
    }

    /// A session the service hands in the header `header` of an answer that
    /// refuses a request with [`HANDED`], carried in the same header; the
    /// first request is sent with none, as no session is known before the
    /// service names one. Every cookie the service sets is kept in `jar`
    /// and carried as well.
    #[must_use]
    pub fn handed(jar: Jar<C>, header: &str) -> Self {
        Self {
            jar,
            opening: Opening::Handed,
            carrying: Carrying::Header,
            header: header.to_owned(),
            refused: HANDED,
            held: Shared::default(),
        }
    }

    /// The session carried in the header `header`, read from the same
    /// header of the answer that opens it, and no longer in cookies alone.
    #[must_use]
    pub fn carried_in(mut self, header: &str) -> Self {
        header.clone_into(&mut self.header);
        self.carrying = Carrying::Header;
        self
    }

    /// The session carried in the header `header`, read from the answer
    /// that opens it by `read`: a token a sign-in answers with in its body,
    /// written as the header is sent, such as `Bearer` and the token.
    #[must_use]
    pub fn read_by(mut self, header: &str, read: Reader) -> Self {
        header.clone_into(&mut self.header);
        self.carrying = Carrying::Read(read);
        self
    }

    /// The session taken for refused where a request is answered with
    /// `status`, in place of [`SIGNED_OUT`] for a sign-in or [`HANDED`] for
    /// a session handed in a header: a service that refuses an expired
    /// session with `403`, or `419`.
    #[must_use]
    pub fn refused_with(mut self, status: u16) -> Self {
        self.refused = status;
        self
    }

    /// The jar that keeps the cookies the service sets: a client that
    /// reads one, or signs out by clearing it, reaches it here.
    #[must_use]
    pub const fn jar(&self) -> &Jar<C> {
        &self.jar
    }

    /// Whether the session is open: signed in to, or handed, and not
    /// refused since.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.held.lock().open
    }

    /// The session forgotten, so the next request opens it again: a
    /// client that signs out, or holds a session it knows to be spent.
    ///
    /// Its token goes, and the cookies its sign-in set are let go from the
    /// jar, whatever value a later answer gave them: neither the next
    /// sign-in nor any request after it carries the session it replaces.
    /// Every other cookie is the jar's to clear.
    pub fn forget(&self) {
        let signed = {
            let mut held = self.held.lock();
            held.token = None;
            held.open = false;
            std::mem::take(&mut held.signed)
        };
        if let Opening::SignIn(sign_in) = &self.opening {
            let url = sign_in.url.expose();
            for cookie in &signed {
                self.jar.let_go(&url, cookie);
            }
        }
    }

    /// `flow`, each request it asks for carrying the session, and sent once
    /// more where it is refused for it after the session is opened again.
    ///
    /// A request is sent again once at most: the answer to the second
    /// sending is the flow's, whatever it is, so a session that cannot be
    /// opened again is read by the flow as the service's refusal. Where a
    /// sign-in is refused, or the answer that opens a session holds none,
    /// the flow fails with a [`SessionError`].
    #[must_use]
    pub fn signed<F: Flow>(&self, flow: F) -> Signed<'_, C, F> {
        Signed {
            session: self,
            flow,
            state: State::Idle,
        }
    }

    /// `request` carrying the session: the jar's cookies for its URL, in
    /// the place of any `Cookie` it carried, and the token in its header.
    fn carry(&self, request: Request) -> Request {
        let url = request.url.expose();
        let cookies = self.jar.header(&url);
        let token = match self.carrying {
            Carrying::Cookies => None,
            Carrying::Header | Carrying::Read(_) => self.held.lock().token.clone(),
        };
        let mut request = request;
        if let Some(cookies) = cookies {
            request = request.replacing("Cookie", cookies);
        }
        if let Some(token) = token {
            request = request.replacing(&self.header, token);
        }
        request
    }

    /// The session `answer` opens, kept: the token it holds, read as the
    /// session is carried, or a cookie the jar kept where it rides in
    /// cookies. `kept` are the cookies of it the jar kept: those a sign-in
    /// set, and none where a refusal hands the session.
    fn open(&self, answer: &Response, kept: Vec<SetCookie>) -> Result<(), SessionError> {
        let token = match self.carrying {
            Carrying::Cookies => None,
            Carrying::Header => answer.headers.get(&self.header).cloned(),
            Carrying::Read(read) => read(answer),
        };
        let opened = match self.carrying {
            Carrying::Cookies => !kept.is_empty(),
            Carrying::Header | Carrying::Read(_) => token.is_some(),
        };
        if !opened {
            return Err(SessionError::new(SessionKind::Unopened, answer));
        }
        let mut held = self.held.lock();
        held.token = token;
        held.open = true;
        held.opened = held.opened.wrapping_add(1);
        held.signed = kept;
        Ok(())
    }

    /// Every cookie `answer` sets kept for `url`, and those the jar kept.
    fn keep(&self, url: &SecretText, answer: &Response) -> Vec<SetCookie> {
        let url = url.expose();
        answer
            .cookies()
            .into_iter()
            .filter(|cookie| self.jar.set(&url, cookie).is_ok())
            .collect()
    }
}

/// Where a flow wrapped by a session is.
enum State {
    /// Nothing asked for yet.
    Idle,
    /// The sign-in to `url` is sent, and `pending` waits for the session
    /// it opens; `again` where `pending` was refused once.
    SigningIn {
        url: SecretText,
        pending: Request,
        again: bool,
    },
    /// `request` is sent carrying the session opened `opened` times;
    /// `again` where it was refused once.
    Sending {
        request: Request,
        opened: u64,
        again: bool,
    },
}

/// A flow whose requests carry a session, made by [`Session::signed`].
pub struct Signed<'s, C, F> {
    session: &'s Session<C>,
    flow: F,
    state: State,
}

impl<C, F> fmt::Debug for Signed<'_, C, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match self.state {
            State::Idle => "idle",
            State::SigningIn { .. } => "signing in",
            State::Sending { .. } => "sending",
        };
        f.debug_struct("Signed")
            .field("session", self.session)
            .field("state", &state)
            .finish_non_exhaustive()
    }
}

impl<C: Clock, F: Flow> Signed<'_, C, F> {
    /// What is sent for `request`, which the flow asks for: the sign-in
    /// first where the session is to be signed in to and is not open, and
    /// `request` carrying the session where it is.
    fn begin(&mut self, request: Request, again: bool) -> Request {
        if let Opening::SignIn(sign_in) = &self.session.opening
            && !self.session.is_open()
        {
            let sign_in = sign_in.clone();
            self.state = State::SigningIn {
                url: sign_in.url.clone(),
                pending: request,
                again,
            };
            return self.session.carry(sign_in);
        }
        self.sending(request, again)
    }

    /// `request` sent carrying the session as it is.
    fn sending(&mut self, request: Request, again: bool) -> Request {
        let opened = self.session.held.lock().opened;
        let carried = self.session.carry(request.clone());
        self.state = State::Sending {
            request,
            opened,
            again,
        };
        carried
    }
}

impl<C: Clock, F: Flow> Flow for Signed<'_, C, F>
where
    F::Error: From<SessionError>,
{
    type Output = F::Output;
    type Error = F::Error;

    fn start(&mut self) -> Request {
        let request = self.flow.start();
        self.begin(request, false)
    }

    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Self::Error> {
        let session = self.session;
        match std::mem::replace(&mut self.state, State::Idle) {
            State::SigningIn {
                url,
                pending,
                again,
            } => {
                let kept = session.keep(&url, &response);
                if !response.succeeded() {
                    return Err(SessionError::new(SessionKind::Refused, &response).into());
                }
                session.open(&response, kept)?;
                Ok(Step::Send(self.sending(pending, again)))
            }
            State::Sending {
                request,
                opened,
                again,
            } => {
                session.keep(&request.url, &response);
                if response.status != session.refused || again {
                    return self.passed(response);
                }
                if session.held.lock().opened != opened {
                    // Another flow opened the session again since this
                    // request was sent: it carries that one.
                    return Ok(Step::Send(self.sending(request, true)));
                }
                match session.opening {
                    Opening::SignIn(_) => {
                        session.forget();
                        Ok(Step::Send(self.begin(request, true)))
                    }
                    Opening::Handed => {
                        session.open(&response, Vec::new())?;
                        Ok(Step::Send(self.sending(request, true)))
                    }
                }
            }
            // An answer to nothing asked for is the flow's to read.
            State::Idle => self.passed(response),
        }
    }

    fn unanswered(&self, http: HttpError) -> Self::Error
    where
        Self::Error: From<HttpError>,
    {
        self.flow.unanswered(http)
    }
}

impl<C: Clock, F: Flow> Signed<'_, C, F> {
    /// What the flow makes of `response`, the next request it asks for
    /// carrying the session.
    fn passed(&mut self, response: Response) -> Result<Step<F::Output>, F::Error> {
        Ok(match self.flow.answer(response)? {
            Step::Send(next) => Step::Send(self.begin(next, false)),
            Step::Done(found) => Step::Done(found),
        })
    }
}

/// Why a session could not be opened, with a name the same in every
/// language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SessionKind {
    /// The sign-in was answered with no success.
    Refused,
    /// The answer that opens a session holds none: no cookie the jar kept,
    /// or no token where one is read.
    Unopened,
}

impl SessionKind {
    /// The kind's name, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Unopened => "unopened",
        }
    }
}

impl fmt::Display for SessionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Refused => "the service refused to sign in",
            Self::Unopened => "the service opened no session",
        })
    }
}

/// Why a session could not be opened, and the status of the answer that
/// opened none. It holds nothing of the answer beside its status: a sign-in
/// refused may say why in words that name the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionError {
    kind: SessionKind,
    status: u16,
}

impl SessionError {
    fn new(kind: SessionKind, answer: &Response) -> Self {
        Self {
            kind,
            status: answer.status,
        }
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> SessionKind {
        self.kind
    }

    /// The kind's name, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The status of the answer that opened no session.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: it answered {}", self.kind, self.status)
    }
}

impl std::error::Error for SessionError {}

#[cfg(test)]
mod tests;
