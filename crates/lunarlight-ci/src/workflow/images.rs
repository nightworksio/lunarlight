//! The container images a workflow runs its jobs in and beside them, and
//! the one a container action runs.

use lunarlight_yaml::{Key, Node, Value};

use super::uses::digest;
use super::{Job, Reading, Workflow, WorkflowError};

/// What an image is written after where it is named and not built: always in
/// an action's `runs.image`, and at will in a job's.
const DOCKER: &str = "docker://";

/// A container image a job or an action names, as written, and the line it is
/// on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    text: String,
    line: usize,
    /// Whether it is built from a file of the action's own.
    built: bool,
}

impl Image {
    /// The text, as written: an image, with its tag or its digest, or the
    /// path of the file an action builds its image from.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The line it is on, from one.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The path of the file it is built from, such as `Dockerfile`, where an
    /// action builds its own image.
    #[must_use]
    pub fn file(&self) -> Option<&str> {
        self.built.then_some(self.text.as_str())
    }

    /// The digest it is named by, `sha256:` and sixty-four hexadecimal
    /// digits in lower case after its `@`, where it is named by one.
    #[must_use]
    pub fn digest(&self) -> Option<&str> {
        digest(&self.text)
    }

    /// Whether what it names cannot change: an image by its digest, or one
    /// built from a file of the action's own, which is as pinned as the
    /// action. What that file builds on is its own to pin, and is not read.
    /// A tag is moved by whoever can push to it, and an expression comes to
    /// what the run says.
    #[must_use]
    pub fn pinned(&self) -> bool {
        self.built || self.digest().is_some()
    }
}

/// The containers that run beside a job: its `services`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Services {
    entries: Vec<Service>,
    expression: Option<String>,
}

impl Services {
    /// Each service, in the order written; none where the whole is an
    /// expression.
    #[must_use]
    pub fn entries(&self) -> &[Service] {
        &self.entries
    }

    /// The expression the whole is written as, where it is one, as text.
    #[must_use]
    pub fn expression(&self) -> Option<&str> {
        self.expression.as_deref()
    }
}

/// A container that runs beside a job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    id: String,
    line: usize,
    image: Option<Image>,
}

impl Service {
    /// Its id, the key it is written under and the name the job reaches it
    /// by.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The line its id is on, from one.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The image it runs; none where it is written as nothing, and the
    /// runner starts none.
    #[must_use]
    pub const fn image(&self) -> Option<&Image> {
        self.image.as_ref()
    }
}

impl Workflow {
    /// Every image its jobs run in and beside them, in the order of the jobs:
    /// each one's `container`, and its `services`. An image a step runs,
    /// `docker://…`, is among its [`uses`](Self::uses).
    pub fn images(&self) -> impl Iterator<Item = &Image> {
        self.jobs().iter().flat_map(Job::images)
    }
}

impl Job {
    /// Every image it runs in and beside it: its `container`, and its
    /// `services` in their order.
    pub fn images(&self) -> impl Iterator<Item = &Image> {
        let services = self.services().map(Services::entries).unwrap_or_default();
        self.container()
            .into_iter()
            .chain(services.iter().filter_map(Service::image))
    }
}

impl Reading<'_> {
    /// The image of a container: text, or a mapping with its `image`. One
    /// written as nothing, which an expression may come to as well, is none.
    pub(super) fn image(&self, node: Node<'_>) -> Result<Option<Image>, WorkflowError> {
        let named = match node.value() {
            Value::Null => return Ok(None),
            Value::Mapping(container) => container.get("image").ok_or_else(|| self.shape(node))?,
            _ => node,
        };
        let text = self.scalar(named)?;
        Ok((!text.is_empty()).then(|| Image {
            text,
            line: self.line(named),
            built: false,
        }))
    }

    /// The `runs.image` of an action: an image after `docker://`, in any
    /// case, or the file it is built from.
    pub(super) fn built(&self, node: Node<'_>) -> Result<Image, WorkflowError> {
        let text = self.scalar(node)?;
        let scheme = text.get(..DOCKER.len());
        Ok(Image {
            built: !scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case(DOCKER)),
            text,
            line: self.line(node),
        })
    }

    /// `services`: a mapping of each to its container, or text that holds an
    /// expression in its place.
    pub(super) fn services(&self, node: Node<'_>) -> Result<Services, WorkflowError> {
        if let Value::String(text) = node.value()
            && text.contains("${{")
        {
            return Ok(Services {
                entries: Vec::new(),
                expression: Some(text.to_owned()),
            });
        }
        let service = |(id, container): (Key<'_>, Node<'_>)| -> Result<Service, WorkflowError> {
            Ok(Service {
                id: id.name().to_owned(),
                line: self.lines.line_of(id.at()),
                image: self.image(container)?,
            })
        };
        let entries = self.mapping(node)?.members().map(service);
        Ok(Services {
            entries: entries.collect::<Result<_, _>>()?,
            expression: None,
        })
    }
}
