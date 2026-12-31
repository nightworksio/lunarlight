# Lunarlight — specification, `site.json`

What a release says of itself, for the site to draw everything it shows
from: the layers, the areas, every module, the pages, Moth's hosts, the
languages and the registries. The site keeps no list of its own, so a
module added here reaches its map, its menus and its install commands with
no change there.

The shape is [`schemas/site.schema.json`](../../schemas/site.schema.json),
and [`schemas/site.example.json`](../../schemas/site.example.json) is one
written from the sources of a commit of the line. The generator that writes
it for each release is described below, and is to be built.

## Versions

A reader ignores a field it does not know, and shows a value of an
enumeration it does not know by its id, or leaves its item out. So adding
a field, or a value, keeps `schema`. Removing a field, renaming one or
changing what one means puts `schema` up by one, and a reader refuses a
version it does not know.

Every object of the schema is closed, and every enumeration listed. That is
for Lunarlight's own check, so that a field the generator writes by mistake
fails in its CI. A reader does not hold a file to it.

## Where each field is read from

| Field | Read from | What keeps it true |
|---|---|---|
| `layers[]` `id`, `name`, `rank`, `group` | the arch table's `Layer`, its order, and SPEC 2.2's label of each part (`SPEC.parts`) | `lunarlight-arch`'s placement and spec rules |
| `layers[].says` | a `says` beside the label of each part in `SPEC.parts` | the spec rule |
| `areas[]` `id`, `name`, `docs` | each page under `.docs/components/`, its name and its title; `moth` for Moth's pages | `docs.py`'s links from the pages' index |
| `areas[].order` | the order of the pages in `.docs/components/README.md` | `docs.py`'s links |
| `areas[].goal` | a `goal` in the front matter of the area's page | none: an area with none shows its name |
| `modules[]` `layer`, `rank`, `adapterOf` | the crate's row in the arch table, which `tables.json` writes out for the kit | the placement rule, and the test that writes `tables.json` |
| `modules[].role` | the row's `Role` and layer, as the table below says | the placement rule |
| `modules[].description` | the crate's `description` | crates.io refuses a crate with none |
| `modules[].plain` | `plain` in the crate's `[package.metadata.lunarlight]` | none: the generator lists each module without one |
| `modules[].needs` | the crate's dependencies on the workspace's crates that are not optional, for any target | the layer rule, which reads the same manifests |
| `modules[].features` | the crate's `[features]`, and the comment above each | cargo |
| `modules[].languages` | a package's directory under `packages/<language>/` with its manifest, and a binding's feature of the module's short name | the spec rule, which holds SPEC 2.3's table to both |
| `modules[].languages[].with` | the binding's features that turn the module on and are no module or layer | the carriers rule of the umbrella and the bindings |
| `modules[].docs` | the section ``## `<name>` `` of an area page; for an adapter, the section of its component's page that names it | none: the first of the generator's checks, below |
| `modules[].examples` | each block of that section whose marker names a file, the run of that file's lines the block is, and their text | `docs.py`, which fails a block that is no run of its file |
| `modules[].vectors` | the `.json` files below `vectors/<name>/` | the vector runners, which read the directory as it is |
| `pages[]` | each page of `.docs/` but the area pages, `todo/` and the indexes: its title, its section, and its place in `.docs/README.md` | `docs.py`'s links |
| `hosts[].target` | the arch table's `TARGETS` | CI builds each host for its target |
| `hosts[].offers` | the hosts' pages, as prose | none: the second of the generator's checks, below |
| `capabilities`, `platforms`, `hostNotes` | the hosts' vocabulary, `crates/lunarlight-moth/hosts.json` | the schema's enumerations, which the generator holds it to |
| `languages`, `registries` | the jobs of `release.yml` and their `registries` input | the release's dry run each night |
| `release` `version`, `commit`, `date`, `tag` | the workspace's version, the commit and its tag | git |
| `release.files` | what `release.yml` attaches, and each file's SHA-256 | the attestation of each |
| `release.breaking` | the release's commits that say `!` or `BREAKING CHANGE`, by the component their scope names | `git-cliff`, which writes the changelog from the same |

A path in the file is from the repository's root and is read at
`release.commit`. An anchor in `docs` is the one GitHub gives the heading:
its text without markup, in small letters, with what is neither a letter,
a digit, `-`, `_` nor a space dropped, and each space a `-`.

An example is `{from, code}`. `from` is `path#L<first>-L<last>`, the lines
the page quotes, and `code` is their text at the commit, so the file stands
alone. A doctest's `///` and its hidden lines are in it, as the file has
them, and the site takes them off as rustdoc does.

## Roles

`role` says what kind of crate a module is. Whether it is one of Moth's
hosts is said by `hosts[]` alone.

| Arch `Role` | Layer | `role` | Crates of the line |
|---|---|---|---|
| `Core` | any | `core` | every component, Moth's core and features, `moth-cli` |
| `Adapter { of }` | any | `adapter` | `crypto-rustcrypto`, `store-d1` and every other adapter |
| `Host` | Tools | `tool` | `check`, `shots`, `bundle`, `ask` |
| `Host` | Moth derive | `macro` | `moth-derive` |
| `Host` | any other | `runtime-glue` | `trace-grpc`, `native`, `stop-tokio`, `mcp-tokio`, `open`, `moth-wasi-http`, `moth-fetch-handler` and the hosts |

## Pages

A page's `section` is its directory's: `start/` is `start`, `guides/`
`tasks`, `moth/` `moth`, and `spec/` and `adr/` `contribute`. A page whose
section is not its directory's says it in its front matter, as
`section: how`; so do the pages at the top of `.docs/`. A page's `order` is
where `.docs/README.md` first links it, and one it does not link comes
after, by its path.

## Installing several modules at once

A carrier's `install` is `{line, each, join, once}`. `line` holds `{each}`,
which is `each` written for each module picked and joined by `join`: so
`npm install {each}`, with `{package}@{version}` joined by a space, takes
three packages in one command. `once` says that `each` is the same for every
module, as for the extension or the Python wheel, so the site shows it once.

A language lists its carriers in the order they are recommended in, the
first the one to take.

## What a release attaches

`release.files` lists each file the release attaches, by its `kind`:

- `php-ext`: an archive of the extension that PIE installs, one for each
  PHP, machine and C library, with `-zts` for a thread-safe PHP;
- `wasm`: the module and its glue, `lunarlight-wasm-<tag>.tar.gz`;
- `swift`: the zips of the Swift package's engine;
- `sbom`: the SPDX of the release's dependencies;
- `proof`: the bundle a page runs the vectors from;
- `docs`: `.docs/` at the tag, as one archive, which is where the site reads
  the pages from, held to its `sha256`.

A preview attaches nothing, so its lists are empty.

## A registry's probe

`registries[].probe` is a `GET` a machine sends to learn whether a registry
holds a package at a version. Each was tried against a package the registry
holds and a version it does not:

| Registry | Tried with | Held | Not held |
|---|---|---|---|
| crates.io | `serde` 1.0.0 | 200 | 404 |
| npm | `@types/node` 20.0.0 | 200 | 404 |
| Packagist | `symfony/console` v7.0.0 | holds `"version":"v7.0.0"` | does not |
| PyPI | `requests` 2.31.0 | 200 | 404 |
| Go | `golang.org/x/text` v0.3.0 | 200 | 404 |
| SwiftPM | `apple/swift-argument-parser` 1.0.0 | 200 | 404 |
| Maven Central | `junit:junit` 4.13.2 | 200 | 404 |
| GitHub releases | an asset of `cli/cli` v2.0.0 | 200 | 404 |

crates.io refuses a request with no `User-Agent`, so a probe sends one.

## The generator

A command of `lunarlight-arch`, which reads the table, the manifests, the
packages and the bindings already. CI writes the file on each push and
holds it to the schema, and to the references the schema cannot check: each
id it names is one it lists.

`release.yml` writes it from the tag, attests it as it does an archive, and
attaches it as `site.json`. The nightly run writes a `preview` from `main`,
with no tag, which is attached nowhere.

## Its checks

**A module the site cannot place is refused in its pull request.** The
arch rules fail a crate with no description, no row, no section of its own
on an area page, or, for an adapter, no mention on its component's page.
A crate of Moth names its page in its manifest, as
`[package.metadata.lunarlight] docs`, since Moth's pages go by subject.

**The words for readers are listed, not refused.** The generator prints
each module with no `plain`, each area with no `goal` and each layer with
no `says`. None of them fails a build.

**The hosts' offers are fields.** Each host crate holds `offers.json`, the
`offers` of the schema. The host's own test holds it to the `Runs` it
starts an application with, for jobs, queues, workflows, later work,
streams and packing. The arch rules hold each module an offer names to the
host's dependencies, optional ones included.

**The hosts' tables are written from those fields.** The table of
[hosts.md](../moth/hosts.md) and those of [moth-hosts.md](moth-hosts.md)
are written from `offers.json` and the names and notes of `hosts.json`,
and a check fails where a table differs, as `tables.json` is written and
checked. Rewording a note changes what a person reads, and nothing a
checker decides.

**A pull request hears what the site relies on.** The site publishes
`uses.json`: the modules, items, vectors and docs pages it reads. CI reads
it, and a pull request whose `site.json` drops or renames one of them gets
a warning that names each. It never fails: the change may be right, and
the site is told before a release carries it.
