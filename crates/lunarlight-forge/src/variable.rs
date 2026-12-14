//! A repository's CI variables: GitHub's Actions variables, GitLab's
//! project variables and Forgejo's Actions variables, listed, read,
//! written and removed.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::Method;
use serde::Deserialize;
use serde_json::json;

use crate::answer::{at_any, json};
use crate::api::{Forge, sized};
use crate::error::Error;
use crate::list::List;
use crate::repository::{Repository, segment};
use crate::single::{Acting, Get};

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

/// A page of GitHub's variables.
#[derive(Deserialize)]
struct HubVariables {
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

/// The variables one page of `forge`'s lists, and how many.
fn page(forge: Forge, body: &[u8]) -> Result<(Vec<Variable>, usize), Error> {
    let read: Vec<Variable> = match forge {
        Forge::GitHub => json::<HubVariables>(body)?
            .variables
            .into_iter()
            .map(HubVariable::read)
            .collect::<Result<_, _>>()?,
        Forge::GitLab => json::<Vec<LabVariable>>(body)?
            .into_iter()
            .map(Variable::from)
            .collect(),
        Forge::Forgejo => json::<Vec<JoVariable>>(body)?
            .into_iter()
            .map(Variable::from)
            .collect(),
    };
    let listed = read.len();
    Ok((read, listed))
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
    fn variables_at(&self) -> &'static str {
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
    fn variable_at(&self, name: &str) -> Result<String, Error> {
        Ok(format!("{}/{}", self.variables_at(), segment(name)?))
    }

    /// The flow that lists its variables. GitHub lists at most 30 of them
    /// on a page, whatever a page asks for, and leads to the next.
    #[must_use]
    pub fn variables(&self) -> List<Variable> {
        let forge = self.forge();
        let size = self.api().read_within().page_on(forge);
        let tail = format!("{}?{}={size}", self.variables_at(), sized(forge));
        List::new(self, &tail, page)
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

    /// The flow that makes the variable `name`, holding `value`. Each forge
    /// refuses one that is there.
    ///
    /// # Errors
    ///
    /// As [`variable`](Self::variable) says.
    pub fn create_variable(&self, name: &str, value: &str) -> Result<Acting, Error> {
        let (tail, body) = match self.forge() {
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
        let request = self.sealed(Method::Post, &tail, &body);
        Ok(Acting::new(self.forge(), request))
    }

    /// The flow that sets the variable `name`, which is there, to hold
    /// `value`.
    ///
    /// # Errors
    ///
    /// As [`variable`](Self::variable) says.
    pub fn update_variable(&self, name: &str, value: &str) -> Result<Acting, Error> {
        let tail = self.variable_at(name)?;
        let method = match self.forge() {
            Forge::GitHub => Method::Patch,
            Forge::GitLab | Forge::Forgejo => Method::Put,
        };
        let request = self.sealed(method, &tail, &json!({ "value": value }));
        Ok(Acting::new(self.forge(), request))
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
