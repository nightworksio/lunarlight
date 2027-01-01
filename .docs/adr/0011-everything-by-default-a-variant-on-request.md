# ADR-0011: Everything by default, a variant on request

**Status:** Accepted
**Date:** 2026-12-07

## Context

Lunarlight is many components, each a crate of its own
([ADR-0001](0001-independent-components-in-layers.md)), and two bindings
that carry some of them to PHP and to JavaScript hosts (SPEC 2.3). Someone
who takes Lunarlight meets it in one of three places: a Rust manifest, the
PHP extension a release attaches, or the WebAssembly module.

In each place the first question is which components to take. A
newcomer cannot answer it yet, and an answer of "none until you name
them" gives them a build that does nothing. Someone who knows what they
need wants the smallest build that does it: a Worker pays for every byte
of its module, and a server for every crate it compiles. Both have to be
served without the second costing the first anything.

The components are layered, and each names only what is below it. A build
of some of them is therefore always a closed set: whatever is taken brings
what it names and nothing else.

## Decision

1. **The default is everything.** The `lunarlight` crate, `ext-lunarlight`
   and the wasm module each turn on, by default, every component they
   carry. A release builds and attaches that default, and nothing else.

2. **A variant is one line.** Each of the three has a Cargo feature per
   component, named by the component's short name (`redact`,
   `egress-reqwest`), and one per layer: `base`, `values`, `engines`,
   `edges` and `proof`. A layer's feature turns on that layer's
   components, and the layers below come in only as the components
   themselves name them. A part of a component that its crate makes
   optional, and that a build may want without, is a feature of its own,
   named `<component>-<part>` after the crate's feature: `webhook-sign`
   turns on `webhook` and `lunarlight-webhook/sign`, so a Worker that only
   verifies carries no signer. A component's own feature turns on its
   crate alone. The `lunarlight` crate has a part for every feature of a
   component's crate but its default, its fakes under `testing` and the
   features that reach across the components (decision 5). A part is in
   the default like everything else, and a layer's feature leaves it to
   the default. The SHA-1 parts of the crypto crates are the exception:
   SHA-1 is broken for anything that must resist a collision, so a build
   names them for a format that still asks for it, and the default leaves
   them out. A variant is:
   - in Rust, `lunarlight = { default-features = false, features = ["redact"] }`;
   - for PHP, `just ext redact,webhook` or `just ext engines`;
   - for JavaScript, `just wasm redact`.

   Each recipe builds that variant alone and says where it wrote it.

3. **The `lunarlight` crate only names the components.** It re-exports
   each under its short name, `lunarlight::redact` for `lunarlight-redact`,
   and holds no code. It stands above the five layers, below the bindings,
   and nothing but a binding or a harness may name it. Each component crate
   stays usable alone, exactly as it is.

4. **An adapter is a feature like a component, and the default carries
   every one.** It is compiled where its host can be: `egress-reqwest`,
   `egress-tokio`, `trace-grpc`, `mcp-tokio`, `store-postgres` and
   `store-sqlite` reach a runtime or a C library that no wasm32 target
   has, so the crate names them off wasm32 alone, and the default builds
   on every target. The adapters of Workers and of Spin
   build everywhere already, and are empty off their host. A layer's
   feature takes the layer's core crates and backends, and none of its
   runtime adapters, so that `engines` or `edges` builds for both wasm32
   targets as a core crate does.

5. **Two features reach into every component that is on.** `problem`
   turns on `lunarlight-problem` and the `problem` conversion of every other
   component in the build, and `js` turns on the `js` feature of each
   component that has one, for a JavaScript host on `wasm32-unknown-unknown`.
   `js` is not in the default, since it is a choice of host rather than a
   component.

6. **What a variant leaves out, a package does itself.** A TypeScript
   package hands its work to a module only where the module names its
   component at the package's own version, so a variant built without it
   leaves the package on its own code. A part is named beside its
   component, as `webhook-sign` beside `webhook`, and a variant without it
   leaves that part alone to the package's code: the verifier uses the
   module and the signer does not. A test builds such a variant and shows
   the package refusing it. In PHP the extension is the component, so a
   variant without one registers none of its classes, and an application
   that needs them loads a build that carries it.

7. **The architecture tests hold all of it.** `lunarlight-arch` fails a
   component that the `lunarlight` crate does not name, re-export and turn
   on by default; a dependency of that crate that is not a component; a
   component a binding carries that is not in its default or in its
   layer's feature; a layer feature that turns on anything else; a
   feature named `<component>-<part>` whose part is no feature of the
   component's crate, that does not turn on the component and that part,
   or that is not in the default, or is and is a SHA-1 part; and a
   feature of a component's crate
   that the `lunarlight` crate has no part for. A new component, or a new
   feature of one, cannot be left out of any of them.

## Alternatives

**Nothing by default: every build names its components.** The smallest
build would be the one a user gets without trying. It lost because the
first build anyone makes would do nothing, a release would have to choose
which components to attach anyway, and a user who wants less already
names what they want.

**A release that attaches a build per layer, or per component.** A user
would download the variant they need. It lost because the variants
multiply with every component and every PHP version and platform, PIE
takes one archive for a platform, and a variant is one command for whoever
needs one.

**A layer's feature that brings the layers below it whole.** `engines`
would bring every value and base component. It lost because no engine
needs every value: a variant of the engines would compile `yaml` and `sse`
for nobody. What an engine needs comes in through its own manifest.

**The adapters off by default.** A default build would never compile a
runtime. It lost because the default is everything, and the adapters that
cannot build on a target are left out on that target alone, so the default
builds everywhere without leaving them out elsewhere.

**No `lunarlight` crate: the components alone.** It lost because a user
who takes a dozen components writes a dozen lines and keeps their versions
in step by hand, while the crate costs nothing: each component is still a
crate of its own.

**`testkit` in the `lunarlight` crate.** It lost because `testkit` is for
tests alone (ADR-0001, decision 4). A test names it as a dev-dependency.

## Consequences

**The default is a large build.** It compiles every component, the runtime
and TLS of `egress-reqwest`, SQLite, Postgres's client and the locale data
of `messageformat`. A user who wants less builds a variant.

**The full module is larger than a Worker wants.** The release attaches it
for a host that does not count bytes. The budgets of SPEC 2.3 hold the
builds of one engine and of `redact` with `webhook`, which a Worker builds
with `just wasm`.

**A new component is added in one place by hand,** its row in the table, in
the same commit as its crate. Its feature, its parts, its layer's feature,
its dependency and its re-export in the `lunarlight` crate are written from
the table and its manifest by `lunarlight-arch umbrella --write`, and the
architecture tests fail a file that is not as written.

A binding that carries it adds it to its default and its layer's feature by
hand.

**What the `lunarlight` crate leaves out.** It carries every component of
the root workspace but `testkit`, which is never shipped, and none of the
host crates `native`, `stop-tokio`, `apart` and `open`. A host crate reaches its
host for itself and carries out no component's port: the adapters that
need one name it, and a program that wants one takes it alone.

**`lunarlight-egress-fastly` and `lunarlight-store-fastly-kv` are not in the
`lunarlight` crate.** Each is a workspace of its own
([ADR-0006](0006-workspaces-of-their-own.md)), whose dependencies the root's
lockfile cannot hold, and each is taken alone.

## Related

- [ADR-0001](0001-independent-components-in-layers.md): the components and
  their layers, which the features follow
- [ADR-0003](0003-one-answer-in-three-languages.md): the packages that hand
  their work to a binding where it carries their component
- SPEC 1.1, 2.2 and 2.3, which this records
