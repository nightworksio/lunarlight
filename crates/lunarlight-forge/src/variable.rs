//! A repository's CI variables: GitHub's Actions variables, GitLab's
//! project variables and Forgejo's Actions variables, listed, read,
//! written and removed, and on GitLab kept masked, raw or protected as a
//! caller asks.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::{Counted, at_any, json, written};
use crate::api::{Forge, sized};
use crate::error::{Error, Kind};
use crate::list::List;
use crate::repository::{Repository, segment};
use crate::single::{Acting, Get};

/// The most variables a page of GitHub's lists, whatever a page asks for:
/// GitHub lists no more, and a page that asks for more is read as a full
/// page cut short.
pub const GITHUB_VARIABLES_PAGE: usize = 30;

/// How GitLab keeps a variable: whether it masks its value in a job's log,
/// whether it reads it as it is rather than expanding the `$` in it, and
/// whether it hands it only to the jobs of protected branches and tags.
/// GitHub and Forgejo keep each variable alike, and take none of these.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct VariableOptions {
    masked: bool,
    raw: bool,
    protected: bool,
}

impl VariableOptions {
    /// None of them: a variable GitLab shows, expands and hands to every
    /// job, as it keeps one by default.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            masked: false,
            raw: false,
            protected: false,
        }
    }

    /// The same, its value masked in a job's log.
    #[must_use]
    pub const fn masked(self) -> Self {
        Self {
            masked: true,
            ..self
        }
    }

    /// The same, its value read as it is, a `$` in it not expanded.
    #[must_use]
    pub const fn raw(self) -> Self {
        Self { raw: true, ..self }
    }

    /// The same, handed only to the jobs of protected branches and tags.
    #[must_use]
    pub const fn protected(self) -> Self {
        Self {
            protected: true,
            ..self
        }
    }

    /// Whether its value is masked in a job's log.
    #[must_use]
    pub const fn is_masked(&self) -> bool {
        self.masked
    }

    /// Whether its value is read as it is.
    #[must_use]
    pub const fn is_raw(&self) -> bool {
        self.raw
    }

    /// Whether it is handed only to the jobs of protected branches and
    /// tags.
    #[must_use]
    pub const fn is_protected(&self) -> bool {
        self.protected
    }

    /// `body`, a GitLab variable's, with these flags, where any are asked
    /// for; else as it is, on any forge.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where any is asked for of GitHub or Forgejo.
    pub(crate) fn flagging(self, forge: Forge, mut body: Value) -> Result<Value, Error> {
        if self == Self::new() {
            return Ok(body);
        }
        if forge != Forge::GitLab {
            return Err(Error::new(Kind::Unsupported));
        }
        if let Some(fields) = body.as_object_mut() {
            fields.insert("masked".to_owned(), Value::Bool(self.masked));
            fields.insert("raw".to_owned(), Value::Bool(self.raw));
            fields.insert("protected".to_owned(), Value::Bool(self.protected));
        }
        Ok(body)
    }
}

/// The flow that makes something that must not be there yet, a variable,
/// and reads only whether the forge did: refused as a
/// [`Kind::Conflict`] where it is there, which each forge answers with
/// `409`, and as an [`Acting`] is otherwise.
///
/// Its request is not said to be repeatable: sent again after it was
/// made, it is refused.
#[derive(Debug)]
pub struct Making {
    forge: Forge,
    acting: Acting,
}

impl Flow for Making {
    type Output = ();
    type Error = Error;

    fn start(&mut self) -> Request {
        self.acting.start()
    }

    /// # Errors
    ///
    /// [`Kind::Conflict`] where it is there, and as [`Acting`] says.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        if response.status == status::CONFLICT {
            return written(self.forge, &response).map(|_| Step::Done(()));
        }
        self.acting.answer(response)
    }
}

/// A CI variable: a name and the text a job reads under it.
///
/// A variable is not a secret, as each forge keeps its secrets apart, but
/// what a job is handed may be anything, so its `Debug` shows its value by
/// its length alone, as a file's content is shown, and a write sends it as
/// a sealed body.
#[derive(Clone, PartialEq, Eq)]
pub struct Variable {
    name: String,
    value: Option<String>,
    created: Option<Timestamp>,
    updated: Option<Timestamp>,
}

impl Variable {
    /// Its name, as the forge writes it: GitHub and Forgejo in upper case.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its value, where the forge shows it: GitLab shows none of a variable
    /// it hides.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// When it was made, on GitHub, which alone says.
    #[must_use]
    pub const fn created(&self) -> Option<Timestamp> {
        self.created
    }

    /// When it last changed, on GitHub, which alone says.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }
}

/// Its name and when it changed, and its value by its length alone.
impl fmt::Debug for Variable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Variable")
            .field("name", &self.name)
            .field("value", &self.value.as_ref().map(String::len))
            .field("created", &self.created)
            .field("updated", &self.updated)
            .finish()
    }
}

/// A variable, as GitHub describes one.
#[derive(Deserialize)]
struct HubVariable {
    name: String,
    value: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl HubVariable {
    fn read(self) -> Result<Variable, Error> {
        Ok(Variable {
            name: self.name,
            value: self.value,
            created: at_any(self.created_at.as_deref())?,
            updated: at_any(self.updated_at.as_deref())?,
        })
    }
}

/// A page of GitHub's variables, with how many it lists in all.
#[derive(Deserialize)]
struct HubVariables {
    total_count: Option<Counted>,
    variables: Vec<HubVariable>,
}

/// A variable, as GitLab describes one.
#[derive(Deserialize)]
struct LabVariable {
    key: String,
    value: Option<String>,
}

/// A variable, as Forgejo describes one, its value as its `data`.
#[derive(Deserialize)]
struct JoVariable {
    name: String,
    data: Option<String>,
}

impl From<LabVariable> for Variable {
    fn from(variable: LabVariable) -> Self {
        Self {
            name: variable.key,
            value: variable.value,
            created: None,
            updated: None,
        }
    }
}

impl From<JoVariable> for Variable {
    fn from(variable: JoVariable) -> Self {
        Self {
            name: variable.name,
            value: variable.data,
            created: None,
            updated: None,
        }
    }
}

/// The variables one page of `forge`'s lists, how many, and how many it
/// lists in all where the page says: GitHub's `total_count`. GitLab says
/// it in its `X-Total`, which the listing reads.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Variable>, usize, Option<u64>), Error> {
    let (read, total): (Vec<Variable>, _) = match forge {
        Forge::GitHub => {
            let page = json::<HubVariables>(body)?;
            let read = page
                .variables
                .into_iter()
                .map(HubVariable::read)
                .collect::<Result<_, _>>()?;
            (read, page.total_count.map(|Counted(total)| total))
        }
        Forge::GitLab => (
            json::<Vec<LabVariable>>(body)?
                .into_iter()
                .map(Variable::from)
                .collect(),
            None,
        ),
        Forge::Forgejo => (
            json::<Vec<JoVariable>>(body)?
                .into_iter()
                .map(Variable::from)
                .collect(),
            None,
        ),
    };
    let listed = read.len();
    Ok((read, listed, total))
}

/// The variable `forge` answered with.
fn one(forge: Forge, body: &[u8]) -> Result<Option<Variable>, Error> {
    Ok(Some(match forge {
        Forge::GitHub => json::<HubVariable>(body)?.read()?,
        Forge::GitLab => json::<LabVariable>(body)?.into(),
        Forge::Forgejo => json::<JoVariable>(body)?.into(),
    }))
}

impl Repository {
    /// Where its variables are, below it.
    pub(crate) fn variables_at(&self) -> &'static str {
        match self.forge() {
            Forge::GitLab => "/variables",
            Forge::GitHub | Forge::Forgejo => "/actions/variables",
        }
    }

    /// Where its variable `name` is, below it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `name` is empty, `.`
    /// or `..`, or longer than is read.
    pub(crate) fn variable_at(&self, name: &str) -> Result<String, Error> {
        Ok(format!("{}/{}", self.variables_at(), segment(name)?))
    }

    /// The flow that lists its variables, with how many there are where
    /// the forge says, as GitHub and GitLab do. GitHub lists at most
    /// [`GITHUB_VARIABLES_PAGE`] of them on a page, whatever a page asks
    /// for, so its pages ask for no more.
    #[must_use]
    pub fn variables(&self) -> List<Variable> {
        let forge = self.forge();
        let size = match forge {
            Forge::GitHub => self
                .api()
                .read_within()
                .page_on(forge)
                .min(GITHUB_VARIABLES_PAGE),
            Forge::GitLab | Forge::Forgejo => self.api().read_within().page_on(forge),
        };
        let tail = format!("{}?{}={size}", self.variables_at(), sized(forge));
        List::counted(self, &tail, page)
    }

    /// The flow that reads the variable `name`: it, or nothing where there
    /// is none.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`](crate::Kind::BadName) where `name` is empty, `.`
    /// or `..`, or longer than is read.
    pub fn variable(&self, name: &str) -> Result<Get<Variable>, Error> {
        let tail = self.variable_at(name)?;
        Ok(Get::new(self.forge(), self.get(&tail), one))
    }

    /// The flow that makes the variable `name`, holding `value`, kept as
    /// each forge keeps one by default. Each forge refuses one that is
    /// there.
    ///
    /// # Errors
    ///
    /// As [`variable`](Self::variable) says.
    pub fn create_variable(&self, name: &str, value: &str) -> Result<Making, Error> {
        self.create_variable_with(name, value, VariableOptions::new())
    }

    /// The flow that makes the variable `name`, holding `value`, kept as
    /// `options` says on GitLab. Each forge refuses one that is there.
    ///
    /// # Errors
    ///
    /// As [`variable`](Self::variable) says, and [`Kind::Unsupported`]
    /// where an option is asked for of GitHub or Forgejo.
    pub fn create_variable_with(
        &self,
        name: &str,
        value: &str,
        options: VariableOptions,
    ) -> Result<Making, Error> {
        let forge = self.forge();
        let (tail, body) = match forge {
            Forge::GitHub => (
                self.variables_at().to_owned(),
                json!({ "name": segment(name).map(|_| name)?, "value": value }),
            ),
            Forge::GitLab => (
                self.variables_at().to_owned(),
                json!({ "key": segment(name).map(|_| name)?, "value": value }),
            ),
            Forge::Forgejo => (self.variable_at(name)?, json!({ "value": value })),
        };
        let request = self.sealed(Method::Post, &tail, &options.flagging(forge, body)?);
        Ok(Making {
            forge,
            acting: Acting::new(forge, request),
        })
    }

    /// The flow that sets the variable `name`, which is there, to hold
    /// `value`.
    ///
    /// # Errors
    ///
    /// As [`variable`](Self::variable) says.
    pub fn update_variable(&self, name: &str, value: &str) -> Result<Acting, Error> {
        self.update_variable_with(name, value, VariableOptions::new())
    }

    /// The flow that sets the variable `name`, which is there, to hold
    /// `value`, and on GitLab to be kept as `options` says.
    ///
    /// # Errors
    ///
    /// As [`variable`](Self::variable) says, and [`Kind::Unsupported`]
    /// where an option is asked for of GitHub or Forgejo.
    pub fn update_variable_with(
        &self,
        name: &str,
        value: &str,
        options: VariableOptions,
    ) -> Result<Acting, Error> {
        let forge = self.forge();
        let tail = self.variable_at(name)?;
        let method = match forge {
            Forge::GitHub => Method::Patch,
            Forge::GitLab | Forge::Forgejo => Method::Put,
        };
        let body = options.flagging(forge, json!({ "value": value }))?;
        let request = self.sealed(method, &tail, &body);
        Ok(Acting::new(forge, request))
    }

    /// The flow that removes the variable `name`.
    ///
    /// # Errors
    ///
    /// As [`variable`](Self::variable) says.
    pub fn delete_variable(&self, name: &str) -> Result<Acting, Error> {
        let tail = self.variable_at(name)?;
        let request = self.api().request(Method::Delete, self.below(&tail));
        Ok(Acting::new(self.forge(), request))
    }
}

#[cfg(test)]
mod tests;
