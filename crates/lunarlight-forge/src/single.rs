//! One request and its answer: an item read, or one the caller opens.

use lunarlight_http::{Flow, Request, Response, Step, status};

use crate::answer::{checked, said, written};
use crate::api::Forge;
use crate::error::{Error, Kind};

/// What reads one item: nothing where the answer is not one of the items
/// asked for, as GitHub answers a pull request asked for as an issue.
pub(crate) type ReadOne<T> = fn(Forge, &[u8]) -> Result<Option<T>, Error>;

/// What tells an answer read from a refusal: [`checked`], or for a write
/// compared with what the branch holds, [`written`].
type Told = for<'r> fn(Forge, &'r Response) -> Result<&'r [u8], Error>;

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

    /// The item `response` holds, or nothing where the forge has none, or
    /// shows none to the token: one answer is all a read takes.
    ///
    /// # Errors
    ///
    /// Where the forge refuses, or answers what is too long or not the item.
    pub(crate) fn found(&self, response: &Response) -> Result<Option<T>, Error> {
        if response.status == status::NOT_FOUND {
            return Ok(None);
        }
        (self.read)(self.forge, checked(self.forge, response)?)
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
        self.found(&response).map(Step::Done)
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
    told: Told,
}

impl<T> Create<T> {
    pub(crate) const fn new(forge: Forge, request: Request, read: ReadOne<T>) -> Self {
        Self {
            forge,
            request,
            read,
            told: checked,
        }
    }

    /// The flow of a write the forge compares with what the branch holds,
    /// whose conflicts it tells by its own statuses, as [`written`] reads
    /// them.
    pub(crate) fn compared(forge: Forge, request: Request, read: ReadOne<T>) -> Self {
        Self {
            told: written,
            ..Self::new(forge, request, read)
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
    /// open with `422`, or answers what is too long or not what it made. A
    /// write compared with what the branch holds is refused as a
    /// [`Kind::Conflict`] or a [`Kind::Missing`] by the forge's statuses.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        (self.read)(self.forge, (self.told)(self.forge, &response)?)?
            .map(Step::Done)
            .ok_or_else(|| Error::new(Kind::Malformed))
    }
}

/// The flow that asks the forge to do something and reads only whether it
/// did: a run or a job started again, a variable written or removed.
///
/// Its request is not said to be repeatable: a run started again twice
/// runs twice.
#[derive(Debug)]
pub struct Acting {
    forge: Forge,
    request: Request,
}

impl Acting {
    pub(crate) const fn new(forge: Forge, request: Request) -> Self {
        Self { forge, request }
    }
}

impl Flow for Acting {
    type Output = ();
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// [`Kind::Missing`] where what it names is not there, or the token may
    /// not see it, as each forge answers both with `404`, with what the
    /// forge said of it, where it said anything, which may tell a caller
    /// more than the status does of why; and as the forge refuses
    /// otherwise.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if response.status == status::NOT_FOUND {
            return Err(Error::answered(
                Kind::Missing,
                response.status,
                said(&response),
            ));
        }
        checked(self.forge, &response).map(|_| Step::Done(()))
    }
}

// The act of the tests is starting a job again, which is CI's.
#[cfg(all(test, feature = "ci"))]
mod tests {
    use lunarlight_testkit::exchange::response;

    use super::*;
    use crate::api::Limits;
    use crate::testing::github;

    #[test]
    fn an_act_on_what_is_not_there_keeps_what_the_forge_said() {
        let mut rerun = github(Limits::default()).rerun_job(5).unwrap();
        rerun.start();
        let mut said = |body: &str| {
            let error = rerun.answer(response(404, &[], body)).unwrap_err();
            assert_eq!((error.reason(), error.status()), (Kind::Missing, Some(404)));
            error.said().map(|said| said.as_str().to_owned())
        };
        assert_eq!(
            said(r#"{"message":"Not Found"}"#).as_deref(),
            Some("Not Found")
        );
        assert_eq!(said("{}"), None);
        assert_eq!(said("not json"), None);
    }
}
