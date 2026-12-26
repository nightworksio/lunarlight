//! One repository read whole: its name, path, visibility, topics and
//! custom properties, its default branch, and how it may be merged.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::answer::{filled, json, number};
use crate::api::Forge;
use crate::error::Error;
use crate::owned::Visibility;
use crate::owner::OwnerKind;
use crate::repository::Repository;
use crate::single::Get;

/// How a merge request may be squashed on GitLab, as its project says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SquashOption {
    /// Never squashed.
    Never,
    /// Always squashed.
    Always,
    /// Squashed unless the author says otherwise.
    DefaultOn,
    /// Squashed where the author asks.
    DefaultOff,
}

impl SquashOption {
    /// Every option, in this order.
    pub const ALL: [Self; 4] = [Self::Never, Self::Always, Self::DefaultOn, Self::DefaultOff];

    /// Its name, as GitLab writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::Always => "always",
            Self::DefaultOn => "default_on",
            Self::DefaultOff => "default_off",
        }
    }
}

// The option GitLab names, where it is one read here: one GitLab adds is
// none, so it is never read as allowing a squash it may not.
lunarlight_named::named!(SquashOption);

/// The ways a repository lets a pull request be merged, each where the
/// forge says: GitHub says them only to a token that may push to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MergeMethods {
    merge: Option<bool>,
    squash: Option<bool>,
    rebase: Option<bool>,
    fast_forward: Option<bool>,
    squash_option: Option<SquashOption>,
}

impl MergeMethods {
    /// Whether it may be merged by a merge commit: GitHub's
    /// `allow_merge_commit`, Forgejo's `allow_merge_commits`, and GitLab's
    /// `merge_method` of `merge`.
    #[must_use]
    pub const fn merge(&self) -> Option<bool> {
        self.merge
    }

    /// Whether it may be squashed: GitHub's and Forgejo's
    /// `allow_squash_merge`, and on GitLab a `squash_option` other than
    /// `never`.
    #[must_use]
    pub const fn squash(&self) -> Option<bool> {
        self.squash
    }

    /// Whether it may be rebased: GitHub's `allow_rebase_merge`, Forgejo's
    /// `allow_rebase`, and GitLab's `merge_method` of `rebase_merge`, a
    /// merge commit over a branch rebased first.
    #[must_use]
    pub const fn rebase(&self) -> Option<bool> {
        self.rebase
    }

    /// Whether it may only be merged where it moves the base forward:
    /// Forgejo's `allow_fast_forward_only_merge`, and GitLab's
    /// `merge_method` of `ff`. GitHub has no such method, and says nothing.
    #[must_use]
    pub const fn fast_forward(&self) -> Option<bool> {
        self.fast_forward
    }

    /// How a merge request is squashed, on GitLab.
    #[must_use]
    pub const fn squash_option(&self) -> Option<SquashOption> {
        self.squash_option
    }
}

/// A GitLab project's merge trains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MergeTrains {
    enabled: bool,
    enforced: bool,
}

impl MergeTrains {
    /// Whether its merge requests are merged through a train.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Whether a merge request must go through the train: a
    /// `merge_train_enforcement` of `enforce_for_all_users` or
    /// `enforce_with_owner_override`, which means nothing where trains are
    /// off.
    #[must_use]
    pub const fn enforced(&self) -> bool {
        self.enforced
    }
}

/// The enforcements of GitLab's merge trains that hold every merge
/// request to the train.
const ENFORCED: [&str; 2] = ["enforce_for_all_users", "enforce_with_owner_override"];

/// One repository, as its forge describes it whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    id: u64,
    name: String,
    title: String,
    path: String,
    url: String,
    visibility: Visibility,
    topics: Vec<String>,
    properties: Vec<(String, Vec<String>)>,
    archived: bool,
    fork: bool,
    template: bool,
    default_branch: Option<String>,
    owner_kind: Option<OwnerKind>,
    merge: MergeMethods,
    merge_trains: Option<MergeTrains>,
    pipeline_must_succeed: Option<bool>,
}

impl Details {
    /// Its id on the forge, which stays the same where it is renamed or
    /// moved; on GitLab the project's number, which names it to
    /// [`Api::project`](crate::Api::project).
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Its own name, the last of its path: on GitLab the project's path,
    /// and not its name, which may hold spaces and which
    /// [`title`](Self::title) is.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The name it shows: a GitLab project's display name, which may hold
    /// spaces and changes without its path, and on GitHub and Forgejo,
    /// which have none, its own [`name`](Self::name).
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Its full path, which names it to
    /// [`Api::repository`](crate::Api::repository).
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Its web page.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Who may see it: private where the forge does not say, so it is never
    /// read as more open than it is.
    #[must_use]
    pub const fn visibility(&self) -> Visibility {
        self.visibility
    }

    /// Its topics, in the order the forge lists them.
    #[must_use]
    pub fn topics(&self) -> &[String] {
        &self.topics
    }

    /// The custom properties GitHub sets on it, each with its values, by
    /// name: one GitHub leaves unset is left out. GitLab and Forgejo have
    /// none.
    #[must_use]
    pub fn properties(&self) -> &[(String, Vec<String>)] {
        &self.properties
    }

    /// Whether it is archived, and takes no more changes.
    #[must_use]
    pub const fn archived(&self) -> bool {
        self.archived
    }

    /// Whether it is a fork of another. GitLab names the project a fork was
    /// made from only where the token may see it, so a fork of one it may
    /// not see is read as none.
    #[must_use]
    pub const fn fork(&self) -> bool {
        self.fork
    }

    /// Whether it is a template others are made from. Never on GitLab,
    /// whose projects are not.
    #[must_use]
    pub const fn template(&self) -> bool {
        self.template
    }

    /// Its default branch, where it has one: an empty repository has none.
    #[must_use]
    pub fn default_branch(&self) -> Option<&str> {
        self.default_branch.as_deref()
    }

    /// Which kind of owner holds it: GitHub's owner's `type` and GitLab's
    /// namespace's `kind`. Forgejo names an organization as it does a user,
    /// and says nothing.
    #[must_use]
    pub const fn owner_kind(&self) -> Option<OwnerKind> {
        self.owner_kind
    }

    /// The ways it lets a pull request be merged.
    #[must_use]
    pub const fn merge(&self) -> &MergeMethods {
        &self.merge
    }

    /// Its merge trains, on GitLab, where GitLab says, as it does on a tier
    /// that has them.
    #[must_use]
    pub const fn merge_trains(&self) -> Option<MergeTrains> {
        self.merge_trains
    }

    /// Whether a merge request is merged only where its pipeline succeeded,
    /// on GitLab.
    #[must_use]
    pub const fn pipeline_must_succeed(&self) -> Option<bool> {
        self.pipeline_must_succeed
    }
}

/// A custom property's value, as GitHub writes it: one text, or several
/// for a property of several choices.
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Property {
    One(String),
    Many(Vec<String>),
}

/// The account a repository is GitHub's or Forgejo's.
#[derive(Deserialize)]
struct HubOwner {
    #[serde(rename = "type")]
    kind: Option<String>,
}

/// A repository, as GitHub and Forgejo describe it, with what each names
/// of how it is merged.
#[derive(Deserialize)]
struct HubDetails {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: String,
    full_name: String,
    html_url: String,
    visibility: Option<String>,
    private: Option<bool>,
    #[serde(default)]
    internal: bool,
    topics: Option<Vec<String>>,
    custom_properties: Option<BTreeMap<String, Option<Property>>>,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    fork: bool,
    is_template: Option<bool>,
    template: Option<bool>,
    #[serde(default, deserialize_with = "filled")]
    default_branch: Option<String>,
    owner: Option<HubOwner>,
    allow_merge_commit: Option<bool>,
    allow_merge_commits: Option<bool>,
    allow_squash_merge: Option<bool>,
    allow_rebase_merge: Option<bool>,
    allow_rebase: Option<bool>,
    allow_fast_forward_only_merge: Option<bool>,
}

impl HubDetails {
    fn read(self, forge: Forge) -> Details {
        // GitHub names who may see it; Forgejo flags it, as GitHub does
        // too, where it names nothing.
        let visibility = match (forge, self.visibility.as_deref()) {
            (Forge::GitHub, Some(said)) => Visibility::named(said),
            _ => Visibility::flagged(self.private, self.internal),
        };
        let owner_kind = match forge {
            Forge::GitHub => {
                self.owner
                    .and_then(|owner| owner.kind)
                    .and_then(|kind| match kind.as_str() {
                        "Organization" => Some(OwnerKind::Organization),
                        "User" => Some(OwnerKind::User),
                        _ => None,
                    })
            }
            Forge::GitLab | Forge::Forgejo => None,
        };
        let merge = match forge {
            Forge::GitHub => MergeMethods {
                merge: self.allow_merge_commit,
                squash: self.allow_squash_merge,
                rebase: self.allow_rebase_merge,
                fast_forward: None,
                squash_option: None,
            },
            Forge::GitLab | Forge::Forgejo => MergeMethods {
                merge: self.allow_merge_commits,
                squash: self.allow_squash_merge,
                rebase: self.allow_rebase,
                fast_forward: self.allow_fast_forward_only_merge,
                squash_option: None,
            },
        };
        Details {
            id: self.id,
            title: self.name.clone(),
            name: self.name,
            path: self.full_name,
            url: self.html_url,
            visibility,
            topics: self.topics.unwrap_or_default(),
            properties: self.custom_properties.map(set).unwrap_or_default(),
            archived: self.archived,
            fork: self.fork,
            template: self.is_template.or(self.template).unwrap_or(false),
            default_branch: self.default_branch,
            owner_kind,
            merge,
            merge_trains: None,
            pipeline_must_succeed: None,
        }
    }
}

/// Each custom property `properties` sets, with its values, by name: one
/// GitHub leaves unset, `null`, is left out.
pub(crate) fn set(properties: BTreeMap<String, Option<Property>>) -> Vec<(String, Vec<String>)> {
    properties
        .into_iter()
        .filter_map(|(name, value)| {
            let values = match value? {
                Property::One(value) => vec![value],
                Property::Many(values) => values,
            };
            Some((name, values))
        })
        .collect()
}

/// The namespace a GitLab project is in.
#[derive(Deserialize)]
struct LabNamespace {
    kind: Option<String>,
}

/// A project, as GitLab describes it.
#[derive(Deserialize)]
struct LabDetails {
    #[serde(deserialize_with = "number")]
    id: u64,
    name: Option<String>,
    path: String,
    path_with_namespace: String,
    web_url: String,
    visibility: Option<String>,
    topics: Option<Vec<String>>,
    #[serde(default)]
    archived: bool,
    forked_from_project: Option<IgnoredAny>,
    #[serde(default, deserialize_with = "filled")]
    default_branch: Option<String>,
    namespace: Option<LabNamespace>,
    merge_method: Option<String>,
    squash_option: Option<String>,
    merge_trains_enabled: Option<bool>,
    merge_train_enforcement: Option<String>,
    only_allow_merge_if_pipeline_succeeds: Option<bool>,
}

impl LabDetails {
    fn read(self) -> Details {
        let method = self.merge_method.as_deref();
        let known = matches!(method, Some("merge" | "rebase_merge" | "ff"));
        let is = |name: &str| known.then(|| method == Some(name));
        let squash_option = self.squash_option.as_deref().and_then(SquashOption::named);
        let merge = MergeMethods {
            merge: is("merge"),
            squash: squash_option.map(|option| option != SquashOption::Never),
            rebase: is("rebase_merge"),
            fast_forward: is("ff"),
            squash_option,
        };
        let enforced = self
            .merge_train_enforcement
            .as_deref()
            .is_some_and(|said| ENFORCED.contains(&said));
        Details {
            id: self.id,
            title: self.name.unwrap_or_else(|| self.path.clone()),
            name: self.path,
            path: self.path_with_namespace,
            url: self.web_url,
            visibility: self
                .visibility
                .as_deref()
                .map_or(Visibility::Private, Visibility::named),
            topics: self.topics.unwrap_or_default(),
            properties: Vec::new(),
            archived: self.archived,
            fork: self.forked_from_project.is_some(),
            template: false,
            default_branch: self.default_branch,
            owner_kind: self
                .namespace
                .and_then(|namespace| namespace.kind)
                .and_then(|kind| match kind.as_str() {
                    "group" => Some(OwnerKind::Organization),
                    "user" => Some(OwnerKind::User),
                    _ => None,
                }),
            merge,
            merge_trains: self
                .merge_trains_enabled
                .map(|enabled| MergeTrains { enabled, enforced }),
            pipeline_must_succeed: self.only_allow_merge_if_pipeline_succeeds,
        }
    }
}

/// The repository `forge` answered with.
fn one(forge: Forge, body: &[u8]) -> Result<Option<Details>, Error> {
    Ok(Some(match forge {
        Forge::GitLab => json::<LabDetails>(body)?.read(),
        Forge::GitHub | Forge::Forgejo => json::<HubDetails>(body)?.read(forge),
    }))
}

impl Repository {
    /// The flow that reads it whole: who may see it, its topics, its custom
    /// properties, its default branch and how it may be merged; or nothing
    /// where there is no such repository, or none the token is shown.
    #[must_use]
    pub fn details(&self) -> Get<Details> {
        Get::new(self.forge(), self.get(""), one)
    }
}

#[cfg(test)]
mod tests;
