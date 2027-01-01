//! What a job says of where and how it runs: its runner, its environment,
//! the shell of its steps, and the secrets it hands a workflow it calls.

use lunarlight_yaml::{Node, Value};

use super::{Reading, Values, WorkflowError};

/// The runner a job asks for: its `runs-on`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunsOn {
    group: Option<String>,
    labels: Vec<String>,
}

impl RunsOn {
    /// The group of runners it asks for, where it names one.
    #[must_use]
    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// The labels the runner must have, in the order written, such as
    /// `ubuntu-latest` or `self-hosted`. An expression is one, as text.
    #[must_use]
    pub fn labels(&self) -> &[String] {
        &self.labels
    }
}

/// The environment a job deploys to, whose rules and secrets it is held to
/// and handed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    name: String,
    url: Option<String>,
}

impl Environment {
    /// Its name, as written.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The address it is deployed at, as written.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

/// What a step's `run` runs in where the step does not say: the
/// `defaults.run` of a job, and behind it that of its workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defaults {
    shell: Option<String>,
    working_directory: Option<String>,
}

impl Defaults {
    /// The shell, as written.
    #[must_use]
    pub fn shell(&self) -> Option<&str> {
        self.shell.as_deref()
    }

    /// The directory, as written.
    #[must_use]
    pub fn working_directory(&self) -> Option<&str> {
        self.working_directory.as_deref()
    }
}

/// The secrets a job hands the reusable workflow it calls: its `secrets`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Handed {
    /// `inherit`: every secret the calling workflow can read.
    Everything,
    /// Each by its name in the called workflow, with what it is given.
    Named(Values),
}

impl Reading<'_> {
    /// `runs-on`: a label, a list of them, or a mapping of a `group` and its
    /// `labels`.
    pub(super) fn runs_on(&self, node: Node<'_>) -> Result<RunsOn, WorkflowError> {
        let Value::Mapping(runner) = node.value() else {
            return Ok(RunsOn {
                group: None,
                labels: self.texts(node)?,
            });
        };
        let labels = runner.get("labels").map(|labels| self.texts(labels));
        Ok(RunsOn {
            group: self.text(runner.get("group"))?,
            labels: labels.transpose()?.unwrap_or_default(),
        })
    }

    /// `environment`: a name, or a mapping of its `name` and its `url`.
    pub(super) fn environment(&self, node: Node<'_>) -> Result<Environment, WorkflowError> {
        let Value::Mapping(environment) = node.value() else {
            return Ok(Environment {
                name: self.scalar(node)?,
                url: None,
            });
        };
        let name = environment.get("name").ok_or_else(|| self.shape(node))?;
        Ok(Environment {
            name: self.scalar(name)?,
            url: self.text(environment.get("url"))?,
        })
    }

    /// The `run` of a `defaults`, where it has one.
    pub(super) fn defaults(
        &self,
        node: Option<Node<'_>>,
    ) -> Result<Option<Defaults>, WorkflowError> {
        let Some(node) = node else {
            return Ok(None);
        };
        let Some(run) = self.mapping(node)?.get("run") else {
            return Ok(None);
        };
        let run = self.mapping(run)?;
        Ok(Some(Defaults {
            shell: self.named(run.get("shell"))?,
            working_directory: self.text(run.get("working-directory"))?,
        }))
    }

    /// The `secrets` of a call: `inherit`, or a mapping of each to what it is
    /// given.
    pub(super) fn handed(&self, node: Option<Node<'_>>) -> Result<Option<Handed>, WorkflowError> {
        if let Some(Value::String("inherit")) = node.map(Node::value) {
            return Ok(Some(Handed::Everything));
        }
        Ok(self.values(node)?.map(Handed::Named))
    }
}
