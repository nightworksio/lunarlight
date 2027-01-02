//! What a Wrangler file deploys: a Worker for the file's own keys, and one
//! for each of its environments.

use std::ffi::OsStr;
use std::fmt;
use std::path::Path;

use crate::error::WranglerError;
use crate::read::{JsonFile, TomlFile, Walk, blanked};

/// What a binding is to, by the key Wrangler lists it under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum BindingKind {
    /// A KV namespace, of `kv_namespaces`.
    Kv,
    /// An R2 bucket, of `r2_buckets`.
    R2,
    /// A D1 database, of `d1_databases`.
    D1,
    /// A Durable Object's namespace, of `durable_objects.bindings`.
    DurableObject,
    /// A queue messages are sent to, of `queues.producers`.
    Queue,
    /// Another Worker, of `services`.
    Service,
    /// A variable, a key of `vars`, whose value [`Deployment::var`] reads.
    Var,
    /// Workers AI, of `ai`.
    Ai,
    /// An Analytics Engine dataset, of `analytics_engine_datasets`.
    AnalyticsEngine,
    /// A Vectorize index, of `vectorize`.
    Vectorize,
    /// A Hyperdrive configuration, of `hyperdrive`.
    Hyperdrive,
    /// Browser Rendering, of `browser`.
    Browser,
    /// The Worker's static assets, of `assets`.
    Assets,
    /// A Workflow, of `workflows`.
    Workflow,
    /// A sender of email, of `send_email`.
    SendEmail,
    /// A client certificate, of `mtls_certificates`.
    MtlsCertificate,
    /// The Worker's version, of `version_metadata`.
    VersionMetadata,
    /// A dispatch namespace of Workers for Platforms, of
    /// `dispatch_namespaces`.
    DispatchNamespace,
    /// Cloudflare Images, of `images`.
    Images,
    /// A secret of a Secrets Store, of `secrets_store_secrets`.
    SecretsStoreSecret,
    /// A pipeline, of `pipelines`.
    Pipeline,
}

impl BindingKind {
    /// The key Wrangler lists it under, `durable_objects` and `queues` for
    /// the tables whose `bindings` and `producers` they are.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Kv => "kv_namespaces",
            Self::R2 => "r2_buckets",
            Self::D1 => "d1_databases",
            Self::DurableObject => "durable_objects",
            Self::Queue => "queues",
            Self::Service => "services",
            Self::Var => "vars",
            Self::Ai => "ai",
            Self::AnalyticsEngine => "analytics_engine_datasets",
            Self::Vectorize => "vectorize",
            Self::Hyperdrive => "hyperdrive",
            Self::Browser => "browser",
            Self::Assets => "assets",
            Self::Workflow => "workflows",
            Self::SendEmail => "send_email",
            Self::MtlsCertificate => "mtls_certificates",
            Self::VersionMetadata => "version_metadata",
            Self::DispatchNamespace => "dispatch_namespaces",
            Self::Images => "images",
            Self::SecretsStoreSecret => "secrets_store_secrets",
            Self::Pipeline => "pipelines",
        }
    }
}

/// The bindings listed as an array of tables: their kind, their key path
/// and the key of each that names the binding.
const LISTED: [(BindingKind, &[&str], &str); 15] = [
    (BindingKind::Kv, &["kv_namespaces"], "binding"),
    (BindingKind::R2, &["r2_buckets"], "binding"),
    (BindingKind::D1, &["d1_databases"], "binding"),
    (
        BindingKind::DurableObject,
        &["durable_objects", "bindings"],
        "name",
    ),
    (BindingKind::Queue, &["queues", "producers"], "binding"),
    (BindingKind::Service, &["services"], "binding"),
    (
        BindingKind::AnalyticsEngine,
        &["analytics_engine_datasets"],
        "binding",
    ),
    (BindingKind::Vectorize, &["vectorize"], "binding"),
    (BindingKind::Hyperdrive, &["hyperdrive"], "binding"),
    (BindingKind::Workflow, &["workflows"], "binding"),
    (BindingKind::SendEmail, &["send_email"], "name"),
    (
        BindingKind::MtlsCertificate,
        &["mtls_certificates"],
        "binding",
    ),
    (
        BindingKind::DispatchNamespace,
        &["dispatch_namespaces"],
        "binding",
    ),
    (
        BindingKind::SecretsStoreSecret,
        &["secrets_store_secrets"],
        "binding",
    ),
    (BindingKind::Pipeline, &["pipelines"], "binding"),
];

/// The bindings written as one table, named by its `binding`.
const SINGLE: [BindingKind; 4] = [
    BindingKind::Ai,
    BindingKind::Browser,
    BindingKind::VersionMetadata,
    BindingKind::Images,
];

/// One binding: what it is to, the name the Worker reaches it by, and the
/// class it runs, where it is to one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Binding {
    kind: BindingKind,
    name: String,
    class: Option<String>,
}

impl Binding {
    /// A binding of `kind` named `name`, which runs no class.
    const fn new(kind: BindingKind, name: String) -> Self {
        Self {
            kind,
            name,
            class: None,
        }
    }

    /// What it is to.
    #[must_use]
    pub const fn kind(&self) -> BindingKind {
        self.kind
    }

    /// The name the Worker reaches it by, on its `env`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The class that runs behind it, the `class_name` of a Durable Object
    /// or of a Workflow, which the Worker exports by that name; none for a
    /// binding of any other kind.
    ///
    /// Where the binding has a `script_name`, the class is that other
    /// Worker's.
    #[must_use]
    pub fn class(&self) -> Option<&str> {
        self.class.as_deref()
    }
}

/// Whether a binding of `kind` is to a class of a Worker's, which its
/// `class_name` names.
const fn is_classed(kind: BindingKind) -> bool {
    matches!(kind, BindingKind::DurableObject | BindingKind::Workflow)
}

/// Each variable whose value is a text, by its name.
///
/// A file may hold a credential in its `vars`, so it shows the names alone.
#[derive(Clone, PartialEq, Eq)]
struct Vars(Vec<(String, String)>);

impl fmt::Debug for Vars {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self.0.iter().map(|(name, _)| name);
        f.debug_list().entries(names).finish()
    }
}

/// What one Worker is deployed with: the file's own keys, or those of one
/// of its environments with what it inherits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deployment {
    worker: Option<String>,
    crons: Option<Vec<String>>,
    bindings: Vec<Binding>,
    vars: Vars,
    consumed: Vec<String>,
}

impl Deployment {
    /// The Worker's name, where the file gives it one. An environment's is
    /// its own `name`, or the file's with `-` and the environment's after
    /// it, as Wrangler names it.
    #[must_use]
    pub fn worker(&self) -> Option<&str> {
        self.worker.as_deref()
    }

    /// The cron triggers, each as the file writes it, which is the text
    /// the runtime says fired: `triggers.crons`, and an environment's the
    /// file's where it writes none of its own.
    ///
    /// Nothing where no `crons` is written: a deployment then keeps the
    /// triggers it had, so a file that says none is `crons = []`.
    #[must_use]
    pub fn crons(&self) -> Option<&[String]> {
        self.crons.as_deref()
    }

    /// Each binding, in the order of [`BindingKind`] and, within one kind,
    /// as the file writes them.
    #[must_use]
    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// The binding named `name`, where there is one.
    #[must_use]
    pub fn binding(&self, name: &str) -> Option<&Binding> {
        self.bindings.iter().find(|binding| binding.name == name)
    }

    /// The value of the variable `name`, a key of `vars`, where it is a
    /// text: none where there is no such variable, which
    /// [`binding`](Self::binding) tells from one that holds a number or a
    /// table. An environment's variables are its own, as Wrangler inherits
    /// none.
    ///
    /// A value is the caller's to keep: nothing else here shows one, as a
    /// file may hold a credential there, which a secret is for.
    #[must_use]
    pub fn var(&self, name: &str) -> Option<&str> {
        let found = self.vars.0.iter().find(|(named, _)| named == name);
        found.map(|(_, value)| value.as_str())
    }

    /// The queues the Worker consumes, of `queues.consumers`.
    #[must_use]
    pub fn consumed(&self) -> &[String] {
        &self.consumed
    }

    /// Of the crons a Worker has jobs for, `handled`, those no trigger of
    /// this deployment fires, in their order: a job that never runs. Each
    /// is compared with a trigger character for character, as the runtime
    /// names the one that fired.
    #[must_use]
    pub fn untriggered<'h>(&self, handled: &[&'h str]) -> Vec<&'h str> {
        let crons = self.crons().unwrap_or_default();
        let fired = |cron: &str| crons.iter().any(|trigger| trigger.as_str() == cron);
        handled
            .iter()
            .copied()
            .filter(|cron| !fired(cron))
            .collect()
    }

    /// The triggers of this deployment that none of `handled` is: a cron
    /// that fires and runs nothing.
    #[must_use]
    pub fn unhandled(&self, handled: &[&str]) -> Vec<&str> {
        let crons = self.crons().unwrap_or_default();
        let unhandled = crons
            .iter()
            .filter(|trigger| !handled.contains(&trigger.as_str()));
        unhandled.map(String::as_str).collect()
    }
}

/// A Wrangler file, read for what it deploys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrangler {
    deployment: Deployment,
    environments: Vec<(String, Deployment)>,
}

impl Wrangler {
    /// A wrangler.toml.
    ///
    /// # Errors
    ///
    /// [`WranglerError::Toml`] for a file TOML's reader refuses, and
    /// [`WranglerError::Shape`] for a key that holds what Wrangler does not
    /// take there.
    pub fn toml(text: &str) -> Result<Self, WranglerError> {
        Self::walked(&TomlFile::read(text)?)
    }

    /// A wrangler.json or a wrangler.jsonc: JSON with comments, and commas
    /// after the last member of an object and the last item of an array,
    /// as Wrangler reads both.
    ///
    /// # Errors
    ///
    /// [`WranglerError::Json`] for a file JSON's reader refuses once its
    /// comments are blanked, at its place in the file, and
    /// [`WranglerError::Shape`].
    pub fn json(text: &str) -> Result<Self, WranglerError> {
        let plain = blanked(text);
        Self::walked(&JsonFile::read(&plain)?)
    }

    /// The file `name`, which a path may lead to, read as what its name
    /// ends in says: `.toml`, `.json` or `.jsonc`.
    ///
    /// # Errors
    ///
    /// [`WranglerError::Unnamed`] for a file of another name, and those of
    /// [`Wrangler::toml`] and [`Wrangler::json`].
    pub fn read(name: &str, text: &str) -> Result<Self, WranglerError> {
        match Path::new(name).extension().and_then(OsStr::to_str) {
            Some("toml") => Self::toml(text),
            Some("json" | "jsonc") => Self::json(text),
            _ => Err(WranglerError::Unnamed),
        }
    }

    /// What the file's own keys deploy.
    #[must_use]
    pub const fn deployment(&self) -> &Deployment {
        &self.deployment
    }

    /// What the environment `name`, a key of `env`, deploys.
    #[must_use]
    pub fn environment(&self, name: &str) -> Option<&Deployment> {
        let found = self.environments.iter().find(|(named, _)| named == name);
        found.map(|(_, deployment)| deployment)
    }

    /// Each environment, by its name, in the order the file writes them.
    pub fn environments(&self) -> impl Iterator<Item = (&str, &Deployment)> {
        let each = self.environments.iter();
        each.map(|(name, deployment)| (name.as_str(), deployment))
    }

    fn walked(file: &impl Walk) -> Result<Self, WranglerError> {
        let deployment = deployed(file, &[])?;
        let mut environments = Vec::new();
        let named = path(&[], &["env"]);
        if file.is_set(&named) {
            let each = file.keys(&named).ok_or_else(|| shape(&named))?;
            for name in each {
                let at = path(&named, &[name.as_str()]);
                if file.keys(&at).is_none() {
                    return Err(shape(&at));
                }
                let own = deployed(file, &at)?;
                environments.push((name.clone(), inherited(own, &deployment, &name)));
            }
        }
        Ok(Self {
            deployment,
            environments,
        })
    }
}

/// An environment's deployment, `own`, with what it takes of the file's
/// own: its triggers where it writes none, its assets where it has none,
/// and its name after the file's where it gives none.
fn inherited(own: Deployment, file: &Deployment, name: &str) -> Deployment {
    let worker = own.worker.or_else(|| {
        file.worker
            .as_ref()
            .map(|worker| format!("{worker}-{name}"))
    });
    let crons = own.crons.or_else(|| file.crons.clone());
    let mut bindings = own.bindings;
    let assets = |binding: &&Binding| binding.kind == BindingKind::Assets;
    if !bindings.iter().any(|binding| assets(&binding)) {
        bindings.extend(file.bindings.iter().filter(assets).cloned());
        bindings.sort_by_key(|binding| binding.kind);
    }
    Deployment {
        worker,
        crons,
        bindings,
        vars: own.vars,
        consumed: own.consumed,
    }
}

/// What the keys at `at`, the file's own or an environment's, deploy.
fn deployed(file: &impl Walk, at: &[String]) -> Result<Deployment, WranglerError> {
    let worker = text(file, &path(at, &["name"]))?;
    let triggers = path(at, &["triggers", "crons"]);
    let crons = if file.is_set(&triggers) {
        Some(texts(file, &triggers)?)
    } else {
        None
    };
    let mut bindings = Vec::new();
    for (kind, under, field) in LISTED {
        let listed = path(at, under);
        for index in items(file, &listed)? {
            let named = path(&listed, &[index.as_str(), field]);
            let name = text(file, &named)?.ok_or_else(|| shape(&named))?;
            let mut binding = Binding::new(kind, name);
            if is_classed(kind) {
                let classed = path(&listed, &[index.as_str(), "class_name"]);
                binding.class = Some(text(file, &classed)?.ok_or_else(|| shape(&classed))?);
            }
            bindings.push(binding);
        }
    }
    for kind in SINGLE {
        let table = path(at, &[kind.name()]);
        if file.is_set(&table) {
            let named = path(&table, &["binding"]);
            let name = text(file, &named)?.ok_or_else(|| shape(&named))?;
            bindings.push(Binding::new(kind, name));
        }
    }
    // A Worker's assets are served with no binding unless it names one.
    if let Some(name) = text(file, &path(at, &["assets", "binding"]))? {
        bindings.push(Binding::new(BindingKind::Assets, name));
    }
    let listed = path(at, &["vars"]);
    let mut vars = Vars(Vec::new());
    if file.is_set(&listed) {
        for name in file.keys(&listed).ok_or_else(|| shape(&listed))? {
            if let Some(value) = file.text(&path(&listed, &[name.as_str()])) {
                vars.0.push((name.clone(), value));
            }
            bindings.push(Binding::new(BindingKind::Var, name));
        }
    }
    bindings.sort_by_key(|binding| binding.kind);
    let mut consumed = Vec::new();
    let consumers = path(at, &["queues", "consumers"]);
    for index in items(file, &consumers)? {
        let queue = path(&consumers, &[index.as_str(), "queue"]);
        consumed.push(text(file, &queue)?.ok_or_else(|| shape(&queue))?);
    }
    Ok(Deployment {
        worker,
        crons,
        bindings,
        vars,
        consumed,
    })
}

/// `at` and `steps` after it.
fn path(at: &[String], steps: &[&str]) -> Vec<String> {
    let mut path = at.to_vec();
    path.extend(steps.iter().map(|step| (*step).to_owned()));
    path
}

/// The text at `at`, where anything is set there.
fn text(file: &impl Walk, at: &[String]) -> Result<Option<String>, WranglerError> {
    if !file.is_set(at) {
        return Ok(None);
    }
    file.text(at).map(Some).ok_or_else(|| shape(at))
}

/// The texts of the array at `at`.
fn texts(file: &impl Walk, at: &[String]) -> Result<Vec<String>, WranglerError> {
    let mut texts = Vec::new();
    for index in items(file, at)? {
        let item = path(at, &[index.as_str()]);
        texts.push(file.text(&item).ok_or_else(|| shape(&item))?);
    }
    Ok(texts)
}

/// The indices, as steps of a path, of the array at `at`: none where
/// nothing is set there.
fn items(file: &impl Walk, at: &[String]) -> Result<Vec<String>, WranglerError> {
    if !file.is_set(at) {
        return Ok(Vec::new());
    }
    let count = file.items(at).ok_or_else(|| shape(at))?;
    Ok((0..count).map(|index| index.to_string()).collect())
}

/// The refusal of the value at `at`.
fn shape(at: &[String]) -> WranglerError {
    WranglerError::Shape(at.join("."))
}

#[cfg(test)]
mod tests;
