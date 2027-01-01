//! An answer whose body is read as it arrives, held to the policy to its
//! end.
//!
//! The head of one passes what a whole answer passes: the checks of each
//! hop, its redirects, its cookies. What is left is the body, which keeps
//! coming after the client has answered. Its length is counted by the
//! [`Streamed`] itself, its idle and its total by the client, which waits
//! for each part; the policy's deadline is over all of a request, so it is
//! kept here, over each piece as over the head.

use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{
    BodyPieces, Boxed, DynBodyPieces, Http, HttpError, Jar, Request, Response, Streamed,
    StreamedHttp,
};
use lunarlight_port::{Raced, first};
use lunarlight_secret::SecretText;

use super::{Egress, Following, Keeping, passed};
use crate::hosted::NoResolver;
use crate::origins::Origins;
use crate::policy::Policy;
use crate::resolver::Resolver;

/// What sends a request the policy let through, in one of the two ways a
/// client answers: so that both pass the same checks, each hop the same.
pub(super) trait Sends: Sync {
    /// What it answers with.
    type Answer: Send;

    /// What it answers `request` with.
    fn exchange(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<Self::Answer, HttpError>> + Send;

    /// The head of `answer`, by which a redirect is followed and a cookie
    /// kept.
    fn head(answer: &Self::Answer) -> &Response;

    /// The most bytes of a body `policy` lets it read.
    fn reads(&self, policy: &Policy) -> usize;
}

/// A client, answering with a whole body.
pub(super) struct Whole<'c, H>(pub(super) &'c H);

impl<H: Http> Sends for Whole<'_, H> {
    type Answer = Response;

    async fn exchange(&self, request: Request) -> Result<Response, HttpError> {
        self.0.send(request).await
    }

    fn head(answer: &Response) -> &Response {
        answer
    }

    fn reads(&self, policy: &Policy) -> usize {
        policy.reads()
    }
}

/// A client, answering with a body still arriving.
struct Arriving<'c, H>(&'c H);

impl<H: StreamedHttp> Sends for Arriving<'_, H> {
    type Answer = Streamed;

    async fn exchange(&self, request: Request) -> Result<Streamed, HttpError> {
        self.0.stream(request).await
    }

    fn head(answer: &Streamed) -> &Response {
        answer.head()
    }

    fn reads(&self, policy: &Policy) -> usize {
        policy.streamed_most
    }
}

impl<H, R> Egress<H, R>
where
    H: StreamedHttp,
    R: Resolver + Timer + Clock + Clone + Send + 'static,
{
    /// The answer to `request` once its head is there, with the policy's
    /// deadline, where it has one, begun as the request does and kept to the
    /// end of the body.
    async fn streamed<C: Clock>(
        &self,
        request: Request,
        origins: Option<&Origins>,
        jar: Option<&Jar<C>>,
    ) -> Result<Streamed, HttpError> {
        let url = request.url.clone();
        let client = Arriving(&self.client);
        // On the heap, as the future of a whole answer is.
        let sending = Box::pin(self.sent(&client, request, origins, jar));
        let Some(deadline) = self.policy.deadline else {
            return sending.await;
        };
        let timer = self.resolver.clone();
        let mut passing: Boxed<'static, ()> =
            Box::pin(async move { timer.sleep(deadline.get()).await });
        // The deadline is asked first, here and for each piece: it is one
        // wait, which begins as it is first asked, and a body that always has
        // more ready would never come to it otherwise.
        let sent = match first(passing.as_mut(), sending).await {
            Raced::One(()) => return Err(passed(&url)),
            Raced::Other(sent) => sent?,
        };
        Ok(sent.around(|pieces| ByDeadline {
            pieces,
            passing,
            url,
        }))
    }
}

/// The pieces of a body, until the policy's deadline passes.
struct ByDeadline {
    pieces: Box<dyn DynBodyPieces>,
    passing: Boxed<'static, ()>,
    /// Where the request began, which its failure names.
    url: SecretText,
}

impl BodyPieces for ByDeadline {
    async fn piece(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        match first(self.passing.as_mut(), self.pieces.piece()).await {
            Raced::One(()) => Err(passed(&self.url)),
            Raced::Other(piece) => piece,
        }
    }
}

/// Each request and each redirect it follows is held to the policy as one
/// whose body is read whole, and so is the body, to its end: to
/// [`streamed_most`](Policy::streamed_most) bytes, and to the policy's
/// deadline. The client holds it to the policy's idle and total.
impl<H, R> StreamedHttp for Egress<H, R>
where
    H: StreamedHttp,
    R: Resolver + Timer + Clock + Clone + Send + 'static,
{
    async fn stream(&self, request: Request) -> Result<Streamed, HttpError> {
        self.streamed(request, None, None::<&Jar<NoResolver>>).await
    }
}

impl<H, R, C> StreamedHttp for Following<'_, H, R, C>
where
    H: StreamedHttp,
    R: Resolver + Timer + Clock + Clone + Send + 'static,
    C: Clock,
{
    async fn stream(&self, request: Request) -> Result<Streamed, HttpError> {
        self.egress
            .streamed(request, Some(self.origins), self.jar)
            .await
    }
}

/// The cookies an answer sets are kept once its head is there.
impl<H, R, C> StreamedHttp for Keeping<H, R, C>
where
    H: StreamedHttp,
    R: Resolver + Timer + Clock + Clone + Send + 'static,
    C: Clock,
{
    async fn stream(&self, request: Request) -> Result<Streamed, HttpError> {
        let jar = Some(self.jar());
        self.egress().streamed(request, None, jar).await
    }
}
