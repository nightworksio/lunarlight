//! The calls of administration and owners past those `call.rs`,
//! `rest.rs` and `app.rs` name: a GitHub App's installations and an app by
//! its slug, CI secrets and variables kept as GitLab is asked, webhooks and
//! integrations, a token's scopes, whose account a token is, access
//! levels, teams and their members,
//! a namespace's kind, workflow and Actions permissions, and an owner's
//! repositories in an order and their custom properties.
//!
//! A call here is named by the key of its object and answered by `flow`,
//! through the adapters of `call.rs`; its input, and how what it finds is
//! written, are said beside it, as the head of `vectors.rs` says them of
//! the calls it names. Where a call takes `{ "organization", "user" }`, it
//! is the owner's of that login, and where it may leave both out, the
//! repository's.
//!
//! - `installations` `{ "organization", "user" }` and
//!   `user_installations` `{}` list installations, each written as
//!   `installation` writes one; `app_by_slug`: an app's slug, written `{
//!   "id", "slug", "client_id", "name", "permissions" }`, `permissions` as
//!   an installation's.
//! - `secret_key` `{}`, written `{ "key_id", "key" }`, `key` in base64;
//!   `secret`: a name, and `secrets` `{}`, each written `{ "name",
//!   "created", "updated" }`; `put_sealed_secret` `{ "name", "key_id",
//!   "sealed" }`, `sealed` in base64, and `put_secret` `{ "name", "value"
//!   }`, which find `null`.
//! - `counted_variables` `{}` lists the variables as `counted` writes a
//!   listing, each by its name; `dated_variable`: a name, read as `dated`
//!   writes a read, the variable by its name.
//! - `hooks` `{ "organization", "user" }`, each hook written `{ "id",
//!   "url", "events", "active", "masked", "kind", "matrix" }`, `url` in
//!   full and `matrix` `{ "homeserver", "room" }` or `null`; `integrations` `{}`,
//!   each written `{ "id", "slug", "title", "active", "events" }`;
//!   `hook_config`: a hook's id, written `{ "url", "content_type" }`;
//!   `create_hook` `{ "url", "secret", "events" }`, `events` the names of
//!   `HookEvent`, finding the hook made.
//! - `token_self` `{}`, written `{ "name", "user_id", "active", "scopes",
//!   "granular_scopes", "expires" }`, `user_id` and `active` each `null`
//!   where GitLab does not say, each granular scope `{ "access",
//!   "permissions", "project", "group" }`, and `expires` a day,
//!   `YYYY-MM-DD`, or `null`.
//! - `identity` `{}`, written `{ "id", "login", "name", "email" }`, `name`
//!   and `email` each `null` where the account has none that is read;
//!   `login` `{}`, written `{ "id", "login", "name" }`; `account`: a
//!   login, and `account_by_id`: a number, each written as `login` writes
//!   one, or `null`.
//! - `token_scopes` `{}`, written as the scopes told, or `null` where none
//!   are.
//! - `own_access` `{}` finds a level's name; `permission`: a login, and
//!   `member_access`: an account's id, each written `{ "level", "said" }`;
//!   `user_id`: a login, finding its id.
//! - `teams` `{ "organization", "user" }`, each team written `{ "id",
//!   "name", "slug" }`; `team_members` `{ "organization", "user", "team",
//!   "inherited" }`, `team` written as `teams` writes one and `inherited`
//!   `true` where it is asked, which may be left out; each member is an
//!   account.
//! - `namespace`: a GitLab path, finding `user` or `group`; `group`: a
//!   GitLab group's path, written `{ "id", "path", "name", "url",
//!   "visibility" }`.
//! - `workflow_permissions` `{}`, written `{ "writes", "approves" }`;
//!   `actions_permissions` `{ "organization", "user" }`, written `{
//!   "enabled", "selected_repositories", "allowed", "said",
//!   "sha_pinning_required" }`, `allowed` the name of `AllowedActions` or
//!   `null`; `selected_actions` `{ "organization", "user" }`, written `{
//!   "github_owned", "verified", "patterns" }`.
//! - `ordered_repositories` `{ "organization", "user", "subgroups", "order"
//!   }`, `order` the name of `RepositoryOrder`, each repository written as
//!   `repositories` writes one, and `repositories_by_rest`, the same of the
//!   forge's REST API, where `order` may be left out; `custom_properties` `{ "organization",
//!   "user" }`, each written `{ "id", "name", "path", "properties" }`,
//!   `properties` a list of `{ "name", "values" }`; `relisted_repositories`
//!   `{ "organization", "user", "validators" }`, the owner's repositories
//!   asked again by `validators` as `relisted` asks a listing, each written
//!   by its path, and of its REST API where `rest` is `true`.

use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_forge::{
    AccessLevel, ActionsPermissions, ActionsSecret, AllowedActions, AppInfo, Error, GranularScope,
    Group, Hook, HookConfig, HookEvent, Identity, Integration, Login, Membership, NamespaceKind,
    NewHook, OwnedRepository, Owner, Permission, Repository, RepositoryOrder, RepositoryProperties,
    SelectedActions, Team, TokenInfo, TokenScopes, Validators, Variable, WorkflowPermissions,
};
use lunarlight_secret::Secret;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use crate::app::{installation, levels};
use crate::call::{Made, acted, got, listed, made};
use crate::forge_core::{counted, dated, relisted};
use crate::item::{account, time};
use crate::rest::{owned_repository, owner, owner_named};

/// An owner, where a call names one.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Whose {
    organization: Option<String>,
    user: Option<String>,
}

impl Whose {
    /// The owner it names, or `None` where it names none.
    fn owner(&self, repository: &Repository) -> Result<Option<Owner>, Error> {
        owner(
            repository,
            self.organization.as_deref(),
            self.user.as_deref(),
        )
    }

    /// The owner it names, which it must.
    fn named(&self, repository: &Repository) -> Result<Owner, Error> {
        owner_named(
            repository,
            self.organization.as_deref(),
            self.user.as_deref(),
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealing {
    name: String,
    key_id: String,
    sealed: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Put {
    name: String,
    value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hooking {
    url: String,
    secret: String,
    events: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    id: Option<u64>,
    name: String,
    slug: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Members {
    #[serde(flatten)]
    whose: Whose,
    team: Named,
    #[serde(default)]
    inherited: bool,
}

/// The validators of a page, as a case writes them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    etag: Option<String>,
    last_modified: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Relist {
    #[serde(flatten)]
    whose: Whose,
    validators: Vec<Given>,
    #[serde(default)]
    rest: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ordered {
    #[serde(flatten)]
    whose: Whose,
    #[serde(default)]
    subgroups: bool,
    order: Option<String>,
}

/// `value` as the input of the call `name`.
fn input<T: DeserializeOwned>(name: &str, value: &Json) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The flow the call `name` makes of `value` on `repository`, or `None`
/// where it is none of this family's.
pub(crate) fn flow(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    type Area = fn(&Repository, &str, &Json) -> Option<Result<Made, Error>>;
    let areas: [Area; 4] = [apps_and_secrets, hooks_and_access, owners, settings];
    areas.iter().find_map(|area| area(repository, name, value))
}

/// The calls of an app's installations, an app by its slug, secrets and
/// variables kept as GitLab is asked.
fn apps_and_secrets(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    let api = repository.api();
    (|| {
        Ok(Some(match name {
            "user_installations" => listed(api.user_installations()?, installation),
            "app_by_slug" => got(api.app(&input::<String>(name, value))?, app),
            "secret_key" => got(repository.secret_key()?, |found| {
                let key = encode_base64(found.key().as_bytes());
                json!({ "key_id": found.key_id(), "key": key })
            }),
            "secret" => got(repository.secret(&input::<String>(name, value))?, secret),
            "secrets" => listed(repository.secrets()?, secret),
            "put_sealed_secret" => {
                let sealing: Sealing = input(name, value);
                let bytes = decode_base64(&sealing.sealed).unwrap();
                acted(repository.put_sealed_secret(&sealing.name, &sealing.key_id, &bytes)?)
            }
            "put_secret" => {
                let put: Put = input(name, value);
                acted(repository.put_secret(&put.name, &Secret::new(put.value))?)
            }
            "counted_variables" => counted(repository.variables(), |found: &Variable| {
                json!(found.name())
            }),
            "dated_variable" => {
                let read = repository.variable(&input::<String>(name, value))?;
                dated(read.dated(), |found: &Variable| json!(found.name()))
            }
            _ => return Ok(None),
        }))
    })()
    .transpose()
}

/// The calls of webhooks, integrations, a token's scopes, whose account a
/// token is, and access levels.
fn hooks_and_access(
    repository: &Repository,
    name: &str,
    value: &Json,
) -> Option<Result<Made, Error>> {
    let api = repository.api();
    (|| {
        Ok(Some(match name {
            "hooks" => match input::<Whose>(name, value).owner(repository)? {
                Some(owner) => listed(owner.hooks()?, hook),
                None => listed(repository.hooks(), hook),
            },
            "integrations" => listed(repository.integrations()?, integration),
            "hook_config" => got(repository.hook_config(input(name, value))?, config),
            "create_hook" => {
                let hooking: Hooking = input(name, value);
                let events: Vec<HookEvent> = hooking.events.iter().map(|one| event(one)).collect();
                let new = NewHook::new(&hooking.url, Secret::new(hooking.secret), &events);
                made(repository.create_hook(&new)?, hook)
            }
            "token_self" => got(api.token_self()?, token),
            "identity" => made(api.identity(), identity),
            "login" => made(api.login(), login),
            "account" => got(api.account(&input::<String>(name, value))?, login),
            "account_by_id" => got(api.account_by_id(input(name, value))?, login),
            "token_scopes" => made(api.token_scopes()?, |found: &TokenScopes| {
                json!(found.told())
            }),
            "own_access" => got(repository.own_access(), |level: &AccessLevel| {
                json!(level.name())
            }),
            "member_access" => got(repository.member_access(input(name, value))?, permission),
            "permission" => got(
                repository.permission(&input::<String>(name, value))?,
                permission,
            ),
            "user_id" => got(api.user_id(&input::<String>(name, value))?, |id: &u64| {
                json!(id)
            }),
            _ => return Ok(None),
        }))
    })()
    .transpose()
}

/// The calls of an owner's installations, teams and their members, a
/// namespace's kind, an owner's repositories in an order and their custom
/// properties.
fn owners(repository: &Repository, name: &str, value: &Json) -> Option<Result<Made, Error>> {
    (|| {
        Ok(Some(match name {
            "installations" => {
                let whose: Whose = input(name, value);
                listed(whose.named(repository)?.installations()?, installation)
            }
            "teams" => listed(
                input::<Whose>(name, value).named(repository)?.teams()?,
                team,
            ),
            "team_members" => {
                let members: Members = input(name, value);
                let named = &members.team;
                let team = Team::new(named.id, &named.name, &named.slug);
                let membership = if members.inherited {
                    Membership::Inherited
                } else {
                    Membership::Direct
                };
                let owner = members.whose.named(repository)?;
                listed(owner.team_members(&team, membership)?, |member| {
                    account(Some(member))
                })
            }
            "namespace" => {
                let kind = repository.api().namespace(&input::<String>(name, value))?;
                got(kind, |kind| json!(NamespaceKind::name(*kind)))
            }
            "group" => {
                let found = repository.api().group(&input::<String>(name, value))?;
                got(found, |group: &Group| {
                    json!({
                        "id": group.id(), "path": group.path(), "name": group.name(),
                        "url": group.url(), "visibility": group.visibility().name(),
                    })
                })
            }
            "ordered_repositories" | "repositories_by_rest" => {
                let ordered: Ordered = input(name, value);
                let owner = ordered.whose.named(repository)?;
                let held = if name == "repositories_by_rest" {
                    owner.repositories_by_rest()
                } else {
                    owner.repositories()
                };
                let held = if ordered.subgroups {
                    held.with_subgroups()
                } else {
                    held
                };
                let held = match &ordered.order {
                    Some(named) => held.ordered(order(named))?,
                    None => held,
                };
                listed(held, owned_repository)
            }
            "custom_properties" => {
                let whose: Whose = input(name, value);
                listed(whose.named(repository)?.custom_properties()?, properties)
            }
            "relisted_repositories" => {
                let relist: Relist = input(name, value);
                let validators: Vec<Validators> = relist
                    .validators
                    .iter()
                    .map(|given| {
                        Validators::given(given.etag.as_deref(), given.last_modified.as_deref())
                    })
                    .collect();
                let owner = relist.whose.named(repository)?;
                let held = if relist.rest {
                    owner.repositories_by_rest()
                } else {
                    owner.repositories()
                };
                relisted(held.relisted(validators)?, |found: &OwnedRepository| {
                    json!(found.path())
                })
            }
            _ => return Ok(None),
        }))
    })()
    .transpose()
}

/// The calls of GitHub's workflow and Actions permissions.
fn settings(repository: &Repository, name: &str, value: &Json) -> Option<Result<Made, Error>> {
    (|| {
        let owner = || input::<Whose>(name, value).owner(repository);
        Ok(Some(match name {
            "workflow_permissions" => got(
                repository.workflow_permissions()?,
                |found: &WorkflowPermissions| workflow(*found),
            ),
            "actions_permissions" => match owner()? {
                Some(owner) => got(owner.actions_permissions()?, actions),
                None => got(repository.actions_permissions()?, actions),
            },
            "selected_actions" => match owner()? {
                Some(owner) => got(owner.selected_actions()?, selected),
                None => got(repository.selected_actions()?, selected),
            },
            _ => return Ok(None),
        }))
    })()
    .transpose()
}

/// The event of `HookEvent` named `name`.
fn event(name: &str) -> HookEvent {
    HookEvent::ALL
        .into_iter()
        .find(|one| one.name() == name)
        .unwrap_or_else(|| panic!("no such hook event: {name}"))
}

/// The order of `RepositoryOrder` named `name`.
fn order(name: &str) -> RepositoryOrder {
    RepositoryOrder::ALL
        .into_iter()
        .find(|one| one.name() == name)
        .unwrap_or_else(|| panic!("no such order: {name}"))
}

fn app(found: &AppInfo) -> Json {
    json!({
        "id": found.id(), "slug": found.slug(), "client_id": found.client_id(),
        "name": found.name(), "permissions": levels(found.permissions()),
    })
}

fn secret(found: &ActionsSecret) -> Json {
    json!({
        "name": found.name(), "created": time(found.created()), "updated": time(found.updated()),
    })
}

fn hook(found: &Hook) -> Json {
    json!({
        "id": found.id(), "url": found.url().map(|url| url.expose().as_str()),
        "events": found.events(), "active": found.active(), "masked": found.masked(),
        "kind": found.kind(),
        "matrix": found.matrix().map(|matrix| {
            json!({ "homeserver": matrix.homeserver(), "room": matrix.room() })
        }),
    })
}

fn integration(found: &Integration) -> Json {
    json!({
        "id": found.id(), "slug": found.slug(), "title": found.title(),
        "active": found.active(), "events": found.events(),
    })
}

fn config(found: &HookConfig) -> Json {
    json!({
        "url": found.url().map(|url| url.expose().as_str()),
        "content_type": found.content_type(),
    })
}

fn token(found: &TokenInfo) -> Json {
    json!({
        "name": found.name(), "user_id": found.user_id(), "active": found.active(),
        "scopes": found.scopes(),
        "granular_scopes": found.granular_scopes().iter().map(granular).collect::<Vec<_>>(),
        "expires": found.expires().map(|day| day.to_string()),
    })
}

fn granular(scope: &GranularScope) -> Json {
    json!({
        "access": scope.access(), "permissions": scope.permissions(),
        "project": scope.project(), "group": scope.group(),
    })
}

fn identity(found: &Identity) -> Json {
    json!({
        "id": found.id(), "login": found.login(), "name": found.name(),
        "email": found.email(),
    })
}

fn login(found: &Login) -> Json {
    json!({ "id": found.id(), "login": found.login(), "name": found.name() })
}

fn permission(found: &Permission) -> Json {
    json!({ "level": found.level().name(), "said": found.said() })
}

fn team(found: &Team) -> Json {
    json!({ "id": found.id(), "name": found.name(), "slug": found.slug() })
}

fn workflow(found: WorkflowPermissions) -> Json {
    json!({ "writes": found.writes(), "approves": found.approves() })
}

fn actions(found: &ActionsPermissions) -> Json {
    json!({
        "enabled": found.enabled(), "selected_repositories": found.selected_repositories(),
        "allowed": found.allowed().map(AllowedActions::name), "said": found.said(),
        "sha_pinning_required": found.sha_pinning_required(),
    })
}

fn selected(found: &SelectedActions) -> Json {
    json!({
        "github_owned": found.github_owned(), "verified": found.verified(),
        "patterns": found.patterns(),
    })
}

fn properties(found: &RepositoryProperties) -> Json {
    let properties: Vec<Json> = found
        .properties()
        .iter()
        .map(|(name, values)| json!({ "name": name, "values": values }))
        .collect();
    json!({
        "id": found.id(), "name": found.name(), "path": found.path(),
        "properties": properties,
    })
}
