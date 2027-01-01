use super::*;

/// A Worker's wrangler.toml as a project writes one: a float and a date
/// beside what is read, every kind of binding, and two environments.
const TOML: &str = r#"
name = "notes"
main = "build/worker/shim.mjs"
compatibility_date = "2026-11-02"
compatibility_flags = ["nodejs_compat"]
workers_dev = false

[build]
command = "cargo install -q worker-build && worker-build --release"

[observability]
enabled = true
head_sampling_rate = 0.25

[triggers]
crons = ["*/5 * * * *", "0 3 * * *"]

[vars]
REGION = "eu"
MAX_NOTES = 500

[assets]
directory = "./public"
binding = "ASSETS"

[[kv_namespaces]]
binding = "SESSIONS"
id = "sessions-namespace"

[[r2_buckets]]
binding = "FILES"
bucket_name = "notes-files"

[[d1_databases]]
binding = "DB"
database_name = "notes"
database_id = "notes-database"
migrations_dir = "migrations"

[durable_objects]
bindings = [{ name = "ROOMS", class_name = "Room" }]

[[migrations]]
tag = "v1"
new_sqlite_classes = ["Room"]

[[queues.producers]]
binding = "MAIL"
queue = "notes-mail"

[[queues.consumers]]
queue = "notes-mail"
max_batch_size = 10

[[services]]
binding = "AUTH"
service = "auth"

[ai]
binding = "AI"

[[analytics_engine_datasets]]
binding = "METRICS"
dataset = "notes_metrics"

[[workflows]]
binding = "EXPORTS"
name = "notes-exports"
class_name = "Export"

[version_metadata]
binding = "VERSION"

[env.staging]
vars = { REGION = "eu-staging" }

[[env.staging.kv_namespaces]]
binding = "SESSIONS"
id = "staging-sessions-namespace"

[env.production]
name = "notes-live"
since = 2026-11-02

[env.production.triggers]
crons = []

[env.production.vars]
REGION = "eu"
"#;

/// The same file as a wrangler.jsonc writes it, with its comments and its
/// trailing commas.
const JSONC: &str = r#"{
  // The Worker, built by worker-build.
  "name": "notes",
  "main": "build/worker/shim.mjs",
  "compatibility_date": "2026-11-02",
  "observability": { "enabled": true, "head_sampling_rate": 0.25 },
  /* Every five minutes, and at night. */
  "triggers": { "crons": ["*/5 * * * *", "0 3 * * *",] },
  "vars": { "REGION": "eu", "MAX_NOTES": 500 },
  "assets": { "directory": "./public", "binding": "ASSETS" },
  "kv_namespaces": [{ "binding": "SESSIONS", "id": "sessions-namespace" }],
  "r2_buckets": [{ "binding": "FILES", "bucket_name": "notes-files" }],
  "d1_databases": [{ "binding": "DB", "database_name": "notes", "database_id": "notes-database" }],
  "durable_objects": { "bindings": [{ "name": "ROOMS", "class_name": "Room" }] },
  "queues": {
    "producers": [{ "binding": "MAIL", "queue": "notes-mail" }],
    "consumers": [{ "queue": "notes-mail", "max_batch_size": 10 }],
  },
  "services": [{ "binding": "AUTH", "service": "auth" }],
  "ai": { "binding": "AI" },
  "analytics_engine_datasets": [{ "binding": "METRICS", "dataset": "notes_metrics" }],
  "workflows": [{ "binding": "EXPORTS", "name": "notes-exports", "class_name": "Export" }],
  "version_metadata": { "binding": "VERSION" },
  "env": {
    "staging": {
      "vars": { "REGION": "eu-staging" },
      "kv_namespaces": [{ "binding": "SESSIONS", "id": "staging-sessions-namespace" }],
    },
    "production": {
      "name": "notes-live", // a name of its own
      "triggers": { "crons": [] },
      "vars": { "REGION": "eu" },
    },
  },
}
"#;

/// Each binding of `deployment`, as its kind and its name.
fn bound(deployment: &Deployment) -> Vec<(BindingKind, &str)> {
    let each = deployment.bindings().iter();
    each.map(|binding| (binding.kind(), binding.name()))
        .collect()
}

/// What the file's own keys of [`TOML`] and [`JSONC`] deploy.
fn held_to_the_file(file: &Wrangler) {
    let deployed = file.deployment();
    assert_eq!(deployed.worker(), Some("notes"));
    let crons = ["*/5 * * * *".to_owned(), "0 3 * * *".to_owned()];
    assert_eq!(deployed.crons(), Some(&crons[..]));
    assert_eq!(
        bound(deployed),
        [
            (BindingKind::Kv, "SESSIONS"),
            (BindingKind::R2, "FILES"),
            (BindingKind::D1, "DB"),
            (BindingKind::DurableObject, "ROOMS"),
            (BindingKind::Queue, "MAIL"),
            (BindingKind::Service, "AUTH"),
            (BindingKind::Var, "REGION"),
            (BindingKind::Var, "MAX_NOTES"),
            (BindingKind::Ai, "AI"),
            (BindingKind::AnalyticsEngine, "METRICS"),
            (BindingKind::Assets, "ASSETS"),
            (BindingKind::Workflow, "EXPORTS"),
            (BindingKind::VersionMetadata, "VERSION"),
        ]
    );
    let classes = deployed.bindings().iter().filter_map(Binding::class);
    assert_eq!(classes.collect::<Vec<_>>(), ["Room", "Export"]);
    let rooms = deployed.binding("ROOMS").unwrap();
    assert_eq!(rooms.class(), Some("Room"));
    assert_eq!(deployed.var("REGION"), Some("eu"));
    // A variable that holds no text is there, and has no text.
    assert_eq!(deployed.var("MAX_NOTES"), None);
    assert_eq!(deployed.var("SESSIONS"), None);
    assert_eq!(deployed.consumed(), ["notes-mail"]);
    let names: Vec<&str> = file.environments().map(|(name, _)| name).collect();
    assert_eq!(names, ["staging", "production"]);
    // An environment inherits the triggers, the assets and a name, and no
    // other binding.
    let staging = file.environment("staging").unwrap();
    assert_eq!(staging.worker(), Some("notes-staging"));
    assert_eq!(staging.crons(), Some(&crons[..]));
    assert_eq!(
        bound(staging),
        [
            (BindingKind::Kv, "SESSIONS"),
            (BindingKind::Var, "REGION"),
            (BindingKind::Assets, "ASSETS"),
        ]
    );
    assert_eq!(staging.var("REGION"), Some("eu-staging"));
    assert_eq!(staging.consumed(), [] as [String; 0]);
    let production = file.environment("production").unwrap();
    assert_eq!(production.worker(), Some("notes-live"));
    assert_eq!(production.crons(), Some(&[][..]));
    assert!(file.environment("preview").is_none());
}

#[test]
fn a_wrangler_toml_is_read_for_what_it_deploys() {
    held_to_the_file(&Wrangler::toml(TOML).unwrap());
}

#[test]
fn a_wrangler_jsonc_says_what_the_same_toml_says() {
    let jsonc = Wrangler::json(JSONC).unwrap();
    held_to_the_file(&jsonc);
    assert_eq!(jsonc, Wrangler::toml(TOML).unwrap());
    assert_eq!(Wrangler::read("worker/wrangler.jsonc", JSONC), Ok(jsonc));
}

#[test]
fn a_file_is_read_as_what_its_name_ends_in() {
    let toml = Wrangler::read("wrangler.toml", "name = \"a\"\n").unwrap();
    assert_eq!(toml.deployment().worker(), Some("a"));
    let json = Wrangler::read("wrangler.json", r#"{"name": "a"}"#).unwrap();
    assert_eq!(json, toml);
    let unnamed = Wrangler::read("wrangler.yaml", "name: a\n").unwrap_err();
    assert_eq!(unnamed.kind(), "unnamed");
}

#[test]
fn the_crons_a_worker_handles_are_held_to_the_triggers_character_for_character() {
    let file = Wrangler::toml(TOML).unwrap();
    let deployed = file.deployment();
    let handled = ["0 3 * * *", "0 4 * * *", "0  3 * * *"];
    assert_eq!(deployed.untriggered(&handled), ["0 4 * * *", "0  3 * * *"]);
    assert_eq!(deployed.unhandled(&handled), ["*/5 * * * *"]);
    // A file that writes no crons fires none that it says.
    let unsaid = Wrangler::toml("name = \"a\"\n").unwrap();
    assert_eq!(unsaid.deployment().crons(), None);
    assert_eq!(unsaid.deployment().untriggered(&handled), handled);
    assert_eq!(unsaid.deployment().unhandled(&handled), [] as [&str; 0]);
    assert_eq!(unsaid.deployment().bindings(), [] as [Binding; 0]);
}

#[test]
fn an_environment_inherits_no_variable() {
    let file = Wrangler::toml("vars = { A = \"a\" }\n[env.staging]\nname = \"b\"\n").unwrap();
    assert_eq!(file.deployment().var("A"), Some("a"));
    assert_eq!(file.environment("staging").unwrap().var("A"), None);
}

#[test]
fn a_deployment_shows_a_variable_s_name_and_never_its_value() {
    let file = Wrangler::toml("vars = { TOKEN = \"hunter2\" }\n").unwrap();
    assert_eq!(file.deployment().var("TOKEN"), Some("hunter2"));
    let shown = format!("{file:?}");
    assert!(shown.contains("vars: [\"TOKEN\"]"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[test]
fn an_environment_of_a_file_with_no_name_has_none() {
    let file = Wrangler::toml("[env.staging]\nworkers_dev = true\n").unwrap();
    let staging = file.environment("staging").unwrap();
    assert_eq!(staging.worker(), None);
    assert_eq!(staging.crons(), None);
}

#[test]
fn assets_served_with_no_binding_name_none() {
    let file = Wrangler::toml("[assets]\ndirectory = \"./public\"\n").unwrap();
    assert_eq!(file.deployment().bindings(), [] as [Binding; 0]);
    let named = Wrangler::toml(concat!(
        "[assets]\nbinding = \"ASSETS\"\n",
        "[env.preview.assets]\nbinding = \"STATIC\"\n",
    ))
    .unwrap();
    // An environment's own assets are its own.
    let preview = named.environment("preview").unwrap();
    assert_eq!(bound(preview), [(BindingKind::Assets, "STATIC")]);
}

#[test]
fn a_key_that_holds_what_wrangler_does_not_take_is_refused_by_its_path() {
    let refused = [
        ("name = 1\n", "name"),
        ("triggers = { crons = \"0 3 * * *\" }\n", "triggers.crons"),
        (
            "[triggers]\ncrons = [\"0 3 * * *\", 3]\n",
            "triggers.crons.1",
        ),
        ("kv_namespaces = { binding = \"A\" }\n", "kv_namespaces"),
        ("[[kv_namespaces]]\nid = \"a\"\n", "kv_namespaces.0.binding"),
        ("[ai]\nmodel = \"a\"\n", "ai.binding"),
        ("vars = \"a\"\n", "vars"),
        (
            "[[queues.consumers]]\nmax_batch_size = 1\n",
            "queues.consumers.0.queue",
        ),
        ("env = 1\n", "env"),
        ("env = { staging = 1 }\n", "env.staging"),
        ("[env.staging]\nname = true\n", "env.staging.name"),
    ];
    for (text, at) in refused {
        let error = Wrangler::toml(text).unwrap_err();
        assert_eq!(error.kind(), "shape", "{text}");
        assert_eq!(error.at(), Some(at), "{text}");
    }
    let error = Wrangler::json(r#"{"durable_objects": {"bindings": [{}]}}"#).unwrap_err();
    assert_eq!(error.at(), Some("durable_objects.bindings.0.name"));
    // A Durable Object and a Workflow each run a class.
    let unclassed = [
        (
            "durable_objects = { bindings = [{ name = \"A\" }] }\n",
            "durable_objects.bindings.0.class_name",
        ),
        (
            "[[workflows]]\nbinding = \"A\"\nclass_name = 1\n",
            "workflows.0.class_name",
        ),
    ];
    for (text, at) in unclassed {
        assert_eq!(Wrangler::toml(text).unwrap_err().at(), Some(at), "{text}");
    }
}

#[test]
fn each_kind_of_binding_is_named_by_the_key_wrangler_lists_it_under() {
    let listed = LISTED.iter().map(|(kind, under, _)| (*kind, under[0]));
    let single = SINGLE.iter().map(|kind| (*kind, kind.name()));
    for (kind, key) in listed.chain(single) {
        assert_eq!(kind.name(), key);
    }
    assert_eq!(BindingKind::Var.name(), "vars");
    assert_eq!(BindingKind::Assets.name(), "assets");
}

#[test]
fn a_refusal_says_what_it_is_and_never_quotes_the_file() {
    let shape = Wrangler::toml("name = 1\n").unwrap_err();
    assert_eq!(
        shape.to_string(),
        "a key holds what Wrangler does not take there"
    );
    assert!(std::error::Error::source(&shape).is_none());
    let toml = Wrangler::toml("name = \"hunter2\n").unwrap_err();
    assert_eq!(toml.at(), None);
    assert!(
        toml.to_string()
            .starts_with("the file is not read as TOML: ")
    );
    assert!(!toml.to_string().contains("hunter2"));
    let json = Wrangler::json("{\"name\": hunter2}").unwrap_err();
    assert_eq!(json.kind(), "json");
    assert!(
        json.to_string()
            .starts_with("the file is not read as JSON: ")
    );
    assert!(!json.to_string().contains("hunter2"));
    assert!(std::error::Error::source(&json).is_some());
    let unnamed = Wrangler::read("wrangler", "").unwrap_err();
    assert_eq!(
        unnamed.to_string(),
        "a Wrangler file is named wrangler.toml, wrangler.json or wrangler.jsonc"
    );
    assert!(std::error::Error::source(&unnamed).is_none());
}

#[test]
fn a_binding_is_found_by_its_name_alone() {
    let file = Wrangler::toml(TOML).unwrap();
    let deployed = file.deployment();
    let found = deployed.binding("DB").unwrap();
    assert_eq!((found.kind(), found.name()), (BindingKind::D1, "DB"));
    let found = deployed.binding("METRICS").unwrap();
    assert_eq!(found.kind(), BindingKind::AnalyticsEngine);
    assert!(deployed.binding("NOWHERE").is_none());
}
