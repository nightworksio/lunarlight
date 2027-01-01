# lunarlight-wrangler

Layer 1, values: a Worker's Wrangler file, read for what it deploys:
the Worker's name, its cron triggers, its bindings and its
environments.

A Worker names the crons it has jobs for and the bindings it reaches,
and the file it is deployed by says which fire and which are there. The
two are written apart, so a job whose cron no trigger fires never runs,
and nothing says so. A check of a deployment, such as one of a doctor's,
reads the file here and holds the Worker to it.

```rust
use lunarlight_wrangler::{BindingKind, Wrangler};

let file = Wrangler::toml(concat!(
    "name = \"notes\"\n",
    "[triggers]\n",
    "crons = [\"0 3 * * *\"]\n",
    "[[kv_namespaces]]\n",
    "binding = \"NOTES\"\n",
    "id = \"notes-namespace\"\n",
))?;
let deployed = file.deployment();
assert_eq!(deployed.worker(), Some("notes"));
assert_eq!(deployed.untriggered(&["0 3 * * *", "*/5 * * * *"]), ["*/5 * * * *"]);
assert_eq!(deployed.binding("NOTES").map(|bound| bound.kind()), Some(BindingKind::Kv));
```

What is here:

- `Wrangler::toml` reads a wrangler.toml, `Wrangler::json` a
  wrangler.json or a wrangler.jsonc, its comments and its commas
  before a closing bracket taken as Wrangler takes them, and
  `Wrangler::read` either by the file's name.
- `Deployment`, what one Worker is deployed with: its name, its
  triggers, its `Binding`s, each of a `BindingKind` and by the name
  the Worker reaches it by, and the queues it consumes.
  `Binding::class` is the class a Durable Object or a Workflow runs,
  and `Deployment::var` the text of the variable it is asked for by
  its name, which nothing else here shows.
  `Deployment::untriggered` and `Deployment::unhandled` hold the
  crons a Worker has jobs for to the triggers, character for character,
  as the runtime names the one that fired.
- `Wrangler::environment`, the deployment of an environment of `env`,
  with what it inherits: the triggers, the assets, and a name after the
  file's. Its other bindings are its own, as Wrangler inherits none.
- `blanked`, JSON with comments written as JSON, for another file of the
  kind.
- `WranglerError`, why a file was not read, by a kind. It never
  quotes the file. With the `problem` feature, which is off by
  default, it explains itself as a `lunarlight_problem::Problem`.

Only what is named here is read, a key at a time: a key it does not
know is passed over. Nothing here touches a disk: the caller reads the
file and hands its text in.
The crate has no twin and no vectors: a deployment is checked where it
is built, and the build of a Worker of this kit is Rust's.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
