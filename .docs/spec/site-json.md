# Lunarlight — specification, `site.json`

What a release says of itself, for the site to draw everything it shows
from: the layers, the areas, every module, the pages, Moth's hosts, the
languages and the registries. The site keeps no list of its own, so a
module added here reaches its map, its menus and its install commands with
no change there.

The shape is [`schemas/site.schema.json`](../../schemas/site.schema.json).
[`site_json.py`](../../.github/scripts/site_json.py) writes the file from
the sources and checks it: `just site` checks the commit, and
`just site /tmp/site.json` keeps what it wrote.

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
| `layers[]` `id`, `name`, `rank`, `group` | `table.rs`: the order of `Layer`, `LAYER_FEATURES`, `FRAMEWORK` and the labels of `SPEC.parts` | `lunarlight-arch`'s placement and spec rules |
| `layers[].says` | `.github/site/vocabulary.json` | none: a layer with none is listed |
| `areas[]` `id`, `docs` | each page under `.docs/components/`, and `.docs/moth/README.md` for `moth` | `docs.py`'s links from the pages' index |
| `areas[].name`, `goal` | the page's front matter, `name` and `goal`; the name is the page's title where it has none | none for `goal`: an area with none is listed |
| `areas[].order` | the order of the pages in `.docs/components/README.md`, those it does not list after | `docs.py`'s links |
| `modules[]` `layer`, `rank`, `adapterOf` | the crate's row under `table/rows/` | the generator holds the kit's rows to `tables.json`, which the arch tests write from the same table |
| `modules[].role` | the row's `Role` and layer, as the table below says | the placement rule |
| `modules[].description` | the crate's `description` | the generator refuses a crate with none |
| `modules[].plain` | `plain` in the crate's `[package.metadata.lunarlight]` | none: a module with none is listed |
| `modules[].needs` | the crate's dependencies on the workspace's crates that are not optional, for any target | the layer rule, which reads the same manifests |
| `modules[].features` | the crate's `[features]`, and the comment above each | cargo |
| `modules[].languages` | a package's directory under `packages/<language>/` with its manifest, and a binding's feature of the module's short name | the spec rule, which holds SPEC 2.3's table to both |
| `modules[].languages[].with` | the binding's features that turn the module on and are no module or layer | the carriers rule of the umbrella and the bindings |
| `modules[].docs` | `docs` in the crate's `[package.metadata.lunarlight]`; else the section ``## `<name>` `` of an area page; else, for an adapter, the section of its component's page that names it | the generator refuses a module with none, and an anchor its page does not have |
| `modules[].examples` | each block of that section whose marker names a file, the run of that file's lines the block is, and their text by `git show` at the commit | `docs.py`, which fails a block that is no run of its file |
| `modules[].vectors` | the `.json` files below `vectors/<name>/` | the vector runners, which read the directory as it is |
| `pages[]` | each page of `.docs/` but those the next paragraph leaves out: its title, its section, and its place in `.docs/README.md` | the generator refuses a page with no section |
| `hosts[]` | `.github/site/hosts.json`, and the target from `table.rs`'s `TARGETS` | the generator refuses a host of the table with no offers, and an offer of a module the host does not depend on |
| `capabilities`, `platforms`, `hostNotes` | `.github/site/vocabulary.json` | the schema's enumerations |
| `languages`, `registries` | `.github/site/vocabulary.json` | a release refuses a registry `release.yml`'s `registries` input does not name; a preview lists it |
| `release` `version`, `commit`, `date`, `tag` | the workspace's version, the commit and the tag a release names | the generator refuses a tag that is not `v` and the version |
| `release.files` | each file attached to the release, by its name, with its SHA-256 | the generator refuses a file no kind names |
| `release.breaking` | the commits since the tag before that say `!` or `BREAKING CHANGE`, by the module their scope names | `git-cliff`, which writes the changelog from the same |

`pages` leaves out `.docs/todo/`, which holds plans, and the indexes that
list pages, `.docs/README.md`, `.docs/components/README.md`,
`.docs/adr/README.md` and Moth's README: the site's menus are its own.
The area pages are `areas`.

A path in the file is from the repository's root and is read at
`release.commit`. An anchor in `docs` is the one GitHub gives the heading:
its text without markup, in small letters, with what is neither a letter,
a digit, `-`, `_` nor a space dropped, and each space a `-`.

## Examples

An example is `{from, code, test}`. `from` is `path#L<first>-L<last>`, the
lines the page quotes, and `code` is their text at the commit, so the file
stands alone. A doctest's `///` and its hidden lines are in it, as the file
has them, and the site takes them off as rustdoc does.

`test` says that the lines are cut from a test: a file under a `tests/` or
`test/` directory, a `tests.rs`, a `*_test.go`, `*Test.php`, `*.test.ts`,
`test_*.py`, `*_test.py`, `*Tests.swift`, `*Test.java` or `*Test.kt`, or a
`#[cfg(test)]` module of a Rust file. The generator lists each module whose
every example is cut from a test.

## Roles

`role` says what kind of crate a module is. Whether it is one of Moth's
hosts is said by `hosts[]` alone.

| Arch `Role` | Layer | `role` | Crates of the line |
|---|---|---|---|
| `Core` | any | `core` | every component, Moth's core and features, `moth-cli` |
| `Adapter { of }` | any | `adapter` | `crypto-rustcrypto`, `store-d1` and every other adapter |
| `Host` | Tools | `tool` | `check`, `shots`, `bundle`, `ask` |
| `Host` | Moth derive | `macro` | `moth-derive` |
| `Host` | any other | `runtime-glue` | `trace-grpc`, `native`, `stop-tokio`, `apart`, `mcp-tokio`, `open`, `moth-wasi-http`, `moth-fetch-handler` and the hosts |

## Pages

A page's `section` is its directory's: `start/` is `start`, `guides/`
`tasks`, `moth/` `moth`, and `spec/` and `adr/` `contribute`. A page whose
section is not its directory's says it in its front matter, as
`section: how`; so do the pages at the top of `.docs/`. A page's `order` is
where `.docs/README.md` first links it, and one it does not link comes
after, by its path.

## A host's offers

An offer is `{has, modules?, platform?, note?}`. `has` alone is a whole
answer: the rest say by what, and what a person should know.

## Installing several modules at once

A carrier's `install` is `{line, each, join, once}`. `line` holds `{each}`,
which is `each` written for each module picked and joined by `join`: so
`npm install {each}`, with `{package}@{version}` joined by a space, takes
three packages in one command. `once` says that `each` is the same for every
module, as for the extension or the Python wheel, so the site shows it once.

A language lists its carriers in the order they are recommended in, the
first the one to take.

SwiftPM names a package it takes by URL by the URL's last part, so a
product of `https://github.com/nightworksio/lunarlight-swift` is
`.product(name: "LunarlightWebhook", package: "lunarlight-swift")`, though
the package calls itself `lunarlight`.

## What a release attaches

`release.files` lists each file the release attaches, by its `kind`:

- `php-ext`: an archive of the extension that PIE installs, one for each
  PHP, machine and C library, with `-zts` for a thread-safe PHP;
- `wasm`: the module and its glue, `lunarlight-wasm-<tag>.tar.gz`;
- `swift`: the zips of the Swift package's engine;
- `sbom`: the SPDX of the release's dependencies;
- `proof`: the bundle a page runs the vectors from;
- `docs`: `.docs/` at the tag, `lunarlight-docs-<tag>.tar.gz`, which is
  where the site reads the pages from, held to its `sha256`.

`release.yml`'s job `site` runs once every job that attaches a file has. It
builds and attaches the docs archive, writes `site.json` over every file
then attached, and attaches and attests both. A preview attaches nothing,
so its lists are empty.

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

## Its checks

CI's job `scripts` writes the file for each push and pull request, holds it to
the schema and to the references the schema cannot check, and keeps it as
an artifact. A broken reference fails it; a word for readers nobody has
written, a `plain`, a `goal` or a `says`, is a notice and fails nothing.

**A module the site cannot place is refused in its pull request:** a crate
with no description, a row with no crate, and a module with no docs of its
own. A crate of Moth names its page in `[package.metadata.lunarlight] docs`,
since Moth's pages go by subject, and so does a crate whose section is
another's.

**The references hold:** each id the file names is one it lists, and a
module needs only modules below it. A host answers every capability, and
an example is in a language the module reaches.

**What is to be built beside it:** each host's test holds its offers to the
`Runs` it starts an application with, the hosts' tables in
[hosts.md](../moth/hosts.md) and [moth-hosts.md](moth-hosts.md) are written
from `hosts.json`, and a pull request that drops what the site's `uses.json`
says it reads gets a warning that names each, and never fails.
