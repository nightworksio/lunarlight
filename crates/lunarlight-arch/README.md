# lunarlight-arch

The architecture rules of a Rust workspace of independent crates in layers,
held as tests. Each rule is a function that takes a table of the
workspace's crates and the workspace itself, and answers every place the
workspace breaks it. Nothing is printed: a test asserts that the answer is
empty, and names each place when it is not.

| Module      | What it holds                                                                                                                                                                  |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `graph`     | Every crate placed, no edge to a higher layer or to its own layer but at a lower rank or where the row lists it, each rank the one its crate's dependencies give it but those its row's `tested_over` lists as dev-dependencies, no adapter a core crate names but for its tests or where its row lists it, no crate of a framework named from outside it, no runtime reached by a core crate, no outside crate a layer or a row's own list does not list, refused, dev-only and optional-only crates, publishing. |
| `manifests` | Every dependency declared in `[workspace.dependencies]`, and a crate's own `clippy.toml` only where its row allows one, as `clippy` writes it: the workspace's less exactly the bans the row lifts, under the crate's own reason. |
| `source`    | No `#[allow]` or `#[expect]`, no `unwrap(`, `expect(`, `panic!` or `todo!` outside `#[cfg(test)]`, `unsafe` only where the row allows it, no derive that prints a credential, and no `serde_json::from_str`, `from_slice` or `from_reader` in a crate of the kit but those `READ_PAST_JSON` lists with why (`strangers`). |
| `shape`     | Every core crate's root denies `clippy::arithmetic_side_effects`; every public error enum and kind is `#[non_exhaustive]` but `SecretError`, whose variants are all there can be, every public error answers `kind()` and every kind `name()`, an error's reasons are answered by `reason()` and its fields are not public; every port is declared in `port!`, and no crate but the port crate boxes a future of its own; no error's code outside the secret crate calls `withheld_text`; a public fixed bound is `MOST_<WHAT>`, never `MAX_…` or `…_LIMIT`; a public `Limits` keeps its bounds private, has `new()` and `Default`, and sets each count by a method named after it that a `most_` of that name answers; outside `http`, no header that carries a credential is given a value built from a raw secret rather than from a `Credential`; a public error or answer names the wait a service asked for `retry_after`, never `wait`, `after` or `delay`, and answers what the service said as an `Option<&Quoted>`, but for `moth`'s `Refusal`, which a server answers a request with; a crate of the framework hands on no component, but a host an adapter or a backend it is built on, and any other crate but a carrier hands on of a component only what its own public API names, listed once in its `lib.rs` under one comment, and never `lunarlight_port::Boxed`, which `port!` names in full. |
| `vectors`   | Shared test vectors under `vectors/<component>/`, in one format.                                                                                                              |
| `readers`   | No vector holds an integer a double does not hold exactly, an answer of `-0`, or a name that begins with a dot, so a reader in every language reads each alike. |
| `kinds`     | The table of components in `vectors/README.md` names every directory of vectors, and every kind of case each asks, whole, in its Rust runner's code, and in the schema of its vectors. |
| `runners`   | A Rust runner for each directory of vectors that answers all of it, each vector read as testkit's one `Vector` and none as a `Vector` of the runner's own. |
| `twins`     | A `tables.json` at the root of every crate that has a package in another language, for a test of the package to read the crate's constants from; the crates listed as declaring no public constant have a package, no such file and no public constant. |
| `lints`     | A crate that cannot inherit the root's lints sets each of them at the same level or a stricter one.                                                                           |
| `umbrella`  | Each carrier has every component it carries on by default and in its layer's feature, and a feature `<component>-<part>` is a feature of the component's crate, turned on with it by default; a whole carrier carries and re-exports every component, has a part for each feature of its crate but its default, `testing` and the features across, names nothing else, and its lists are what `umbrella::written` writes from the table and the components' manifests. |
| `readmes`   | A README for every crate with a library and every package that is installed, and a crate's is its crate doc as Markdown.                                                      |
| `spec`      | SPEC's diagram of the layers, its table of twins and bindings, and each heading of a layer's file name exactly the table's crates, and say "(Rust only)" exactly where no other language has a package; the tables of `.docs/components.md` name every component of each layer, and say truly which PHP and TypeScript have. |
| `scratch`   | No test names what it writes by `process::id`, which a fresh runner hands out again: no file of a package that is not shipped, and no item under `#[cfg(test)]`, names it. |
| `strays`    | Every test that makes testkit's `ScriptedHttp`, `ScriptedSql` or `ScriptedInfer`, or cassette's `Replay`, itself or through a helper of its own, ends it with `finish()`, or builds an HTTP fake with `.strays_answered()`, which says the test lets a stray request be refused. |
| `twice`     | No function body, its locals renamed, written in two files of the workspace but those `twice.txt` knows of, each with why; and no line of `twice.txt` that is no copy any more. |
| `versions`  | Every version written by hand, in a manifest and each crate of ours it asks for by its path, a `package.json`, a `composer.json`, a `pyproject.toml` and the pins of ours it requires, a TypeScript, Python, Go or Swift constant, or what a page or a project to start from asks for a package of ours at, is the root manifest's. |

Lunarlight's own table is `table::TABLE`, in `src/table.rs`, and the
binary prints from it for the build steps:

- `cargo run -p lunarlight-arch -- core|engines|js|hosts|standalone`
  prints lists, where `hosts` pairs each of Moth's host crates with the
  target it is built for, and `standalone` names each workspace of its own
  under `standalone/`, which CI gates one job each.
- `cargo run -p lunarlight-arch -- readme <crate directory>` prints the
  README a crate's doc gives, which is what its `README.md` is held to.
- `cargo run -p lunarlight-arch -- clippy --write` writes every crate's
  own `clippy.toml` from the workspace's and the crate's row, keeping the
  comment at its top that says why the crate lifts what it lifts, and
  prints each file it wrote. Without `--write` it writes nothing, and
  fails naming each file that is not what it would write.
- `cargo run -p lunarlight-arch -- umbrella --write` writes the
  features, the dependencies and the re-exports of each whole carrier
  from the table and the components' manifests, below a line that each
  file keeps what is its own above, and prints each file it wrote.
  Without `--write` it writes nothing, and fails naming each file that
  is not what it would write.
- `cargo run -p lunarlight-arch -- vector-schema <component>` prints the
  schema of a component's vectors its row in `vectors/README.md` gives,
  which is what `schemas/vectors/<component>.schema.json` is held to.
- `git diff --name-only <base> | cargo run -p lunarlight-arch -- affected`
  prints what a change reaches, the crates, the TypeScript packages and
  the vectors, or `everything`, which CI's jobs follow.
- `cargo run -p lunarlight-arch -- versions` prints every place a version
  is written by hand, its file, line and version apart by a tab, which
  the release train writes the next version into.

## In another workspace

The rules read no facts of their own, so another workspace keeps only its
table and its tests. The crate is not published; name it as a git (or path)
dependency in the root manifest:

```toml
[workspace.dependencies]
lunarlight-arch = { git = "https://github.com/nightworksio/lunarlight", rev = "<commit>" }
```

and as a dev-dependency of the crate whose tests hold the rules:

```toml
[dev-dependencies]
lunarlight-arch.workspace = true
```

Then write the table, with the workspace's own layers, and one test per
rule:

<!-- not run: it names the crates and layers of another workspace -->

```rust
use std::path::Path;

use lunarlight_arch::{Allows, Bans, Reach, Role, Row, Table, Workspace, graph, manifests, source};

/// The layers, lowest first: a crate may name a crate of a lower one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Layer {
    Model,
    Work,
    Binary,
    Tooling,
}

const TABLE: Table<Layer> = Table {
    rows: &[
        Row::new("acme-model", Layer::Model, Role::Core),
        Row::new("acme-work", Layer::Work, Role::Host),
        Row {
            // The binary reads its own argv.
            bans: Bans::Lifts(&["std::env::args_os"]),
            ..Row::new("acme-cli", Layer::Binary, Role::Host)
        },
        Row {
            bans: Bans::Own,
            ..Row::new("acme-arch", Layer::Tooling, Role::Tooling)
        },
    ],
    // The workspaces below the root's, each by its directory: none.
    workspaces: &[],
    file: "crates/acme-arch/tests/arch.rs",
    prefix: "acme-",
    runtimes: &[Reach { name: "tokio", what: "an async runtime" }],
    // What a core crate of the model may name from outside the table.
    allows: &[Allows { layer: Layer::Model, outside: &["serde"] }],
    // The layers of a framework over the crates, which none below names:
    // none.
    framework: &[],
    refused: &[Reach { name: "reqwest", what: "an HTTP client" }],
    dev_only: &[],
    runs_fakes: &[],
    tested_with: &[],
    optional_only: &[],
    unpublished: true,
    // The directories of vectors that only the crate answers: none.
    crate_only: &[],
};

fn workspace() -> Workspace {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Workspace::read(&root).expect("cargo metadata describes the workspace")
}

fn held(rule: &str, broken: Vec<String>) {
    assert!(broken.is_empty(), "{rule}:\n  {}\n", broken.join("\n  "));
}

#[test]
fn the_dependency_graph_keeps_its_rules() {
    let found = graph::violations(&TABLE, &workspace());
    held("the dependency graph breaks a rule", found.iter().map(ToString::to_string).collect());
}

#[test]
fn every_source_keeps_its_rules() {
    let found = source::findings(&TABLE, &workspace()).expect("every source can be read");
    held("a source breaks a rule", found.iter().map(ToString::to_string).collect());
}

#[test]
fn every_manifest_keeps_its_rules() {
    let found = manifests::findings(&TABLE, &workspace()).expect("every manifest can be read");
    held("a manifest breaks a rule", found.iter().map(ToString::to_string).collect());
}
```

What each field of a row and of the table means is written on it, in
`src/layout.rs`. A few things to know:

- `Workspace::read` runs `cargo metadata --locked`, so the lockfile must be
  committed and current. `Workspace::from_metadata` takes metadata the
  caller has already read, with this crate's version of `cargo_metadata`.
- A repository with more Cargo workspaces than the root's lists each in
  `Table::workspaces` and reads them all with `Workspace::read_every`, so
  their crates are rows like any other. `workspace::unlisted` names a
  workspace on disk the list leaves out.
- What a crate reaches, which the runtime rule reads, comes from the graph
  cargo resolves for the whole workspace, where a feature one crate turns
  on is on for every crate that shares the dependency. A workspace whose
  binary turns on a runtime feature of a dependency its core crates share
  reads `Workspace::read(&root)?.alone()?` instead, which asks
  `cargo tree` what each crate reaches when it is built alone, with its
  default features, as an application that takes the crate gets it. The
  union holds more, so a workspace without such a feature keeps it. A
  workspace that holds what its build scripts run to the same lists reads
  `alone_through(Edges::NormalAndBuild)`, which follows each crate's
  build-dependencies, and its dependencies', too.
- A row with `stops_allowed` is a fuzz harness: it keeps every source rule
  but the ban on `unwrap`, `expect`, `panic!` and `todo!`.
- A crate is tooling by its role, whatever layer its row gives it: it names
  no crate of the table but those of `Table::tested_with` and those its
  row lists in `siblings`, as dev-dependencies, and none names it.
- A core crate names a crate whose role is `Role::Adapter` or
  `Role::Backend` only as a dev-dependency: it takes the port, and its
  caller hands over what carries it out. A row's `adapters` lists the ones
  it may name otherwise.
- A backend, `Role::Backend`, carries out a port over other ports and
  reaches no runtime, so every rule of a core crate holds it: runtimes, its
  layer's outside crates, arithmetic, the conversion of its errors, and the
  wasm32 builds `core` lists. An adapter, `Role::Adapter`, reaches a
  runtime or a host's library, and is held to none of these. It may adapt
  a crate of a lower layer; `tables` then writes it as a component of its
  own layer, and `spec` asks for a heading of its own.
- A host crate, `Role::Host`, reaches its host for itself and carries out
  no port: no carrier carries it.
- `manifests` holds a crate's own `clippy.toml` to what `clippy::written`
  makes of the one at the workspace's root, which must exist.
- `vectors` and `runners` assume Lunarlight's layout of shared vectors,
  and `twins` its packages in other languages; a workspace without them
  does not call them.
- The sentences the findings print are worded for Lunarlight. A workspace
  that wants its own words matches on `graph::Violation`, whose variants
  carry every name, or on `source::Rule`.
