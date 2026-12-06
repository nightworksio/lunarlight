# Vectors

A vector is one input and the answer every implementation must give for it.
The Rust crate, the PHP package, the PHP extension, the TypeScript package
and the wasm build of a component all read the same files, so "the same
input gives the same answer in every language" is a test that runs, not a
promise (SPEC 2.1, principle 7; [ADR-0003](../.docs/adr/0003-one-answer-in-three-languages.md)).

## Where a vector lives

```
vectors/<component>/<case>.json
```

`<component>` is the crate's name without `lunarlight-`: `redact`, `webhook`,
`statement`. `<case>` may have directories in it, such as
`vectors/webhook/stripe/tolerance-exceeded.json`. A file that is not `.json`
is raw input a vector names, such as a bank's export beside the vector that
expects its statement.

## The format

One file holds one case, a JSON object with exactly these four keys:

```json
{
  "component": "webhook",
  "case": "stripe/tolerance-exceeded",
  "input": { "vendor": "stripe", "headers": [], "body": "", "now": "2026-01-01T00:00:00Z" },
  "expect": { "error": "outside_tolerance" }
}
```

| Key | What it holds |
|-----|---------------|
| `component` | The directory under `vectors/` the file is in. |
| `case` | The file's path below that directory, without `.json`. A case is named once, by where it is. |
| `input` | What the engine is handed. Its shape belongs to the component, which documents it in its own crate. Bytes that are not text are base64 in a string, and a large input is a file beside the vector, named by a relative path. |
| `expect` | Either `{ "ok": <answer> }`, with the answer as the component serialises it, or `{ "error": "<kind>" }`. |

An error is expected by its **kind** alone: a `snake_case` name that is the
same in every language, such as `wrong_signature` or `unbalanced`. A vector
never expects a message, because the wording of a message is each language's
own and may improve without changing the answer.

No other key is read, so a key that is misspelled is refused rather than
ignored. Adding a key to the format changes this file and
`crates/lunarlight-arch/src/vectors.rs` in the same pull request.

`lunarlight-arch` holds every file to this format in its
`every_vector_is_in_the_format` test, before any implementation reads one.

## Running them

```sh
just vectors
```

runs [`run.sh`](run.sh), which finds every implementation that exists and
runs the vectors through it. It finds them by where they are:

| Implementation | It exists when | It is run with |
|----------------|----------------|----------------|
| Rust | `crates/lunarlight-<component>/tests/vectors.rs` exists | `cargo nextest run -p lunarlight-<component> --test vectors` |
| PHP package | `packages/php/<component>/composer.json` exists | `composer run-script vectors` in that directory |
| TypeScript package | `packages/ts/<component>/package.json` exists | `pnpm run vectors` in that directory |
| wasm build | `bindings/wasm/` exists | `bindings/wasm/vectors.sh` |

The PHP extension is the one implementation `run.sh` does not run. It is a
workspace of its own, which builds against a PHP with `php-config` and
against libclang, so `just php-ext` runs `bindings/php/vectors.sh`, and a CI
job of its own does.

The run passes while an implementation does not exist yet, and it fails
when:

- an implementation that exists fails a vector, or its command fails for any
  other reason, a missing tool included;
- `vectors/<component>/` holds a vector and the Rust crate has no
  `tests/vectors.rs` to run it, so a vector cannot be added and never read;
- `tests/vectors.rs` exists and its component has no vector, or it runs no
  test, so a runner cannot pass by reading nothing;
- a PHP or TypeScript package of a component that has vectors defines no
  `vectors` script, or the wasm binding has no `vectors.sh`.

Each implementation's runner reads every `.json` file under its component's
directory, and fails on a file it cannot run. How it does that is its own
package's work (P2 for Rust, P4 for PHP and TypeScript).

The Rust runner builds its directory into itself with
`include_dir!("$CARGO_MANIFEST_DIR/../../vectors/<component>")` rather than
naming its files, so a vector cannot be passed over for not being listed.
Cargo rebuilds the runner when a file it holds changes, and not when one is
added, so the crate's `build.rs` prints
`cargo::rerun-if-changed=../../vectors/<component>`, and a vector that was
just added is run by the next `just vectors` or `just test`. `lunarlight-arch`
fails while a component with vectors lacks either.

## Changing an engine

A pull request that changes an engine (a crate of layer 2), or any other
component that has vectors, changes that component's vectors too, and CI's
`vectors-touched` step fails one that does not. Which implementations a
component has does not matter here: one that exists only in Rust is held to
its vectors by its Rust runner alone. A change that cannot alter an answer, such as a comment or a rename
inside the crate, says so with a `Vectors: unchanged, <why>` line in a
commit message of the pull request.
