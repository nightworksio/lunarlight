//! One request and its answer: an item read, or one the caller opens.

use lunarlight_http::{Flow, Request, Response, Step, status};

use crate::answer::checked;
use crate::api::Forge;
use crate::error::{Error, Kind};

/// What reads one item: nothing where the answer is not one of the items
/// asked for, as GitHub answers a pull request asked for as an issue.
pub(crate) type ReadOne<T> = fn(Forge, &[u8]) -> Result<Option<T>, Error>;

/// The flow that reads one item: it, or nothing where the forge has none,
/// or shows none to the token.
#[derive(Debug)]
pub struct Get<T> {
    forge: Forge,
    request: Request,
    read: ReadOne<T>,
}

impl<T> Get<T> {
    pub(crate) const fn new(forge: Forge, request: Request, read: ReadOne<T>) -> Self {
        Self {
            forge,
            request,
            read,
        }
    }
}

impl<T> Flow for Get<T> {
    type Output = Option<T>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// Where the forge refuses, or answers what is too long or not the item.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if response.status == status::NOT_FOUND {
            return Ok(Step::Done(None));
        }
        (self.read)(self.forge, checked(self.forge, &response)?).map(Step::Done)
    }
}

/// The flow that opens an item, a comment or a release, and reads what the
/// forge made of it.
///
/// Its request is not said to be repeatable: sent twice, it opens two.
#[derive(Debug)]
pub struct Create<T> {
    forge: Forge,
    request: Request,
    read: ReadOne<T>,
}

impl<T> Create<T> {
    pub(crate) const fn new(forge: Forge, request: Request, read: ReadOne<T>) -> Self {
        Self {
            forge,
            request,
            read,
        }
    }
}

impl<T> Flow for Create<T> {
    type Output = T;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// Where the forge refuses, as it does a repository the token may not
    /// write to with `404` or `403` and a pull request whose branch has one
    /// open with `422`, or answers what is too long or not what it made.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        (self.read)(self.forge, checked(self.forge, &response)?)?
            .map(Step::Done)
            .ok_or_else(|| Error::new(Kind::Malformed))
    }
}
