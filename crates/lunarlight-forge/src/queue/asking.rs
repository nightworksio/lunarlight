//! What a forge's GraphQL API is asked of a merge queue besides its
//! entries: whether a pull request waits in GitHub's, and whether the API
//! takes a mutation, as a server older than the merge queue does not.

use lunarlight_http::{Flow, Request, Response, Step, status};
use serde::Deserialize;
use serde_json::json;

use crate::answer::json;
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::graphql;
use crate::issue::blank;
use crate::repository::{Repository, numbered};

/// What reads a GraphQL answer, handed what the flow looks for in it: the
/// one thing asked of, or nothing where what it asks of is not there.
type Read<T> = fn(Forge, &Response, &str) -> Result<Option<T>, Error>;

/// The flow that asks a forge's GraphQL API one thing, and reads its
/// answer: it, or nothing where what it asks of is not there, or the
/// forge shows none of it to the token.
#[derive(Debug)]
pub struct Asking<T> {
    forge: Forge,
    request: Request,
    read: Read<T>,
    sought: String,
}

impl<T> Flow for Asking<T> {
    type Output = Option<T>;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As the forge refuses the query, and [`Kind::Declined`] where its
    /// answer lists errors other than that what it asks of is not there,
    /// each saying why; [`Kind::RateLimited`] where they are the rate
    /// limit's.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if response.status == status::NOT_FOUND || not_there(&response) {
            return Ok(Step::Done(None));
        }
        (self.read)(self.forge, &response, &self.sought).map(Step::Done)
    }
}

/// The type of the error GitHub's GraphQL API lists where what a field
/// names is not there.
const NOT_FOUND: &str = "NOT_FOUND";

/// The errors a GraphQL answer lists, each by its type alone.
#[derive(Deserialize)]
struct Errors {
    #[serde(default)]
    errors: Vec<Typed>,
}

/// An error a GraphQL answer lists, by its type.
#[derive(Deserialize)]
struct Typed {
    #[serde(rename = "type")]
    kind: Option<String>,
}

/// Whether `response` says that what the query asks of is not there: a
/// success whose every error is of the type [`NOT_FOUND`], at whichever
/// field, as GitHub answers a repository, or a pull request in one, that
/// it has no such one of.
fn not_there(response: &Response) -> bool {
    response.succeeded()
        && response
            .body
            .as_deref()
            .and_then(|body| json::<Errors>(body).ok())
            .is_some_and(|said| {
                !said.errors.is_empty()
                    && said
                        .errors
                        .iter()
                        .all(|error| error.kind.as_deref() == Some(NOT_FOUND))
            })
}

/// The query of whether a pull request waits in GitHub's merge queue.
const IN_QUEUE: &str = "query($owner: String!, $name: String!, $number: Int!) { \
repository(owner: $owner, name: $name) { pullRequest(number: $number) { isInMergeQueue } } }";

/// The data [`IN_QUEUE`] answers.
#[derive(Deserialize)]
struct InQueue {
    repository: Option<Pulled>,
}

/// The repository [`IN_QUEUE`] asks of.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pulled {
    pull_request: Option<Queued>,
}

/// What GitHub says of a pull request's place in its merge queue.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Queued {
    is_in_merge_queue: bool,
}

/// Whether the pull request [`IN_QUEUE`] asks of waits in the queue.
fn in_queue(forge: Forge, response: &Response, _sought: &str) -> Result<Option<bool>, Error> {
    Ok(graphql::data::<InQueue>(forge, response)?
        .and_then(|data| data.repository)
        .and_then(|repository| repository.pull_request)
        .map(|pull| pull.is_in_merge_queue))
}

/// The query of the mutations a GraphQL API takes, by their names.
const MUTATIONS: &str = "query { __type(name: \"Mutation\") { fields { name } } }";

/// The data [`MUTATIONS`] answers.
#[derive(Deserialize)]
struct Typing {
    #[serde(rename = "__type")]
    mutation: Option<Fields>,
}

/// The fields of the type of the API's mutations.
#[derive(Deserialize)]
struct Fields {
    fields: Option<Vec<Field>>,
}

/// A field, by its name.
#[derive(Deserialize)]
struct Field {
    name: String,
}

impl Repository {
    /// The flow that asks whether the pull request `number` waits in
    /// GitHub's merge queue, its `isInMergeQueue`: nothing where there is
    /// no such pull request.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] but on GitHub: GitLab tells it by the
    /// [`car`](Self::car) of the merge request, and Forgejo has no queue;
    /// and [`Kind::BadName`] where `number` is larger than
    /// [`MOST_NUMBER`](crate::MOST_NUMBER).
    pub fn in_merge_queue(&self, number: u64) -> Result<Asking<bool>, Error> {
        if self.forge() != Forge::GitHub {
            return Err(Error::new(Kind::Unsupported));
        }
        let number = numbered(number)?;
        let (owner, name) = self.path().split_once('/').unwrap_or_default();
        let variables = json!({ "owner": owner, "name": name, "number": number });
        Ok(Asking {
            forge: self.forge(),
            request: graphql::request(self.api(), IN_QUEUE, &variables),
            read: in_queue,
            sought: String::new(),
        })
    }
}

impl Api {
    /// The flow that asks whether the API's GraphQL schema takes the
    /// mutation `name`, as its introspection lists the mutations: a GitHub
    /// Enterprise Server older than the merge queue takes no
    /// `enqueuePullRequest`. Nothing where the API answers no schema.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on Forgejo, which has no GraphQL API, and
    /// [`Kind::BadName`] where `name` is blank.
    pub fn graphql_takes(&self, name: &str) -> Result<Asking<bool>, Error> {
        if self.forge() == Forge::Forgejo {
            return Err(Error::new(Kind::Unsupported));
        }
        if blank(name) {
            return Err(Error::new(Kind::BadName));
        }
        Ok(Asking {
            forge: self.forge(),
            request: graphql::request(self, MUTATIONS, &json!({})),
            read: takes,
            sought: name.to_owned(),
        })
    }
}

/// Whether the schema [`MUTATIONS`] answers takes the mutation `name`: not
/// where it has no type of mutations, or that type names no fields.
fn takes(forge: Forge, response: &Response, name: &str) -> Result<Option<bool>, Error> {
    Ok(graphql::data::<Typing>(forge, response)?.map(|typing| {
        typing
            .mutation
            .and_then(|mutation| mutation.fields)
            .is_some_and(|fields| fields.iter().any(|field| field.name == name))
    }))
}

#[cfg(test)]
mod tests;
