//! `Lunarlight\Ci\…`: the CI a job runs in, the run's own OIDC ID token, and
//! JSON written to a log on one line, over the crate.
//!
//! Every token, and the address one is asked at, is a credential: each
//! leaves as a `Lunarlight\Secret\Secret`, the variables of a job are kept
//! out of every trace, and an `IdTokenError` names a variable and never its
//! value. What a job writes to its log, its outputs and its summary is
//! written so that no runner reads a command in it that the job did not
//! mean, and the commands it means, an annotation and a mask, are written as
//! every runner reads them. What a job's variables say of its run, its
//! workflow and its CI's results service are Rust's alone.

mod error;
mod id_token;
mod log;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;

use crate::identity::Classes;

pub(crate) use error::{IdTokenError, IdTokenReason};
pub(crate) use id_token::{Ask, Asking, IdToken};
pub(crate) use log::{Annotation, Level, Log, LogLine, OutputError, OutputFault};

/// A CI whose jobs' variables are read, by the name every language spells it
/// with, in the order they are told apart.
#[php_enum]
#[php(name = "Lunarlight\\Ci\\Ci")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ci {
    /// Forgejo Actions.
    #[php(value = "forgejo_actions")]
    ForgejoActions,
    /// Gitea Actions.
    #[php(value = "gitea_actions")]
    GiteaActions,
    /// GitHub Actions.
    #[php(value = "github_actions")]
    GithubActions,
    /// GitLab CI.
    #[php(value = "gitlab_ci")]
    Gitlab,
    /// Buildkite.
    #[php(value = "buildkite")]
    Buildkite,
    /// `CircleCI`.
    #[php(value = "circleci")]
    Circleci,
    /// Azure Pipelines.
    #[php(value = "azure_pipelines")]
    AzurePipelines,
    /// Bitbucket Pipelines.
    #[php(value = "bitbucket_pipelines")]
    BitbucketPipelines,
    /// Jenkins.
    #[php(value = "jenkins")]
    Jenkins,
}

impl Ci {
    /// The case the crate's CI is, by its name, or none for one PHP has no
    /// case for yet.
    pub(crate) fn of(ci: lunarlight_ci::Ci) -> Option<Self> {
        Self::try_from(ci.name()).ok()
    }
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Ci>()
        .enumeration::<IdTokenReason>()
        .identity_class::<IdTokenError>()
        .identity_class::<Ask>()
        .identity_class::<Asking>()
        .identity_class::<IdToken>()
        .identity_class::<Log>()
        .identity_class::<LogLine>()
        .identity_class::<Annotation>()
        .identity_class::<OutputError>()
}

/// The enums of the component, registered as `http`'s are.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    crate::cases::plain::<Level>()?;
    crate::cases::plain::<OutputFault>()
}
