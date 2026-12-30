# Lunarlight — specification, `site.json`

What a release says of itself, for the site to draw everything it shows
from: the layers, the areas, every module, Moth's hosts, the languages and
the registries. The site keeps no list of its own, so a module added here
reaches its map, its menus and its install commands with no change there.

The shape is [`schemas/site.schema.json`](../../schemas/site.schema.json),
and [`schemas/site.example.json`](../../schemas/site.example.json) is one
written from the sources of a commit of the line. The generator that writes
it for each release is described below, and is to be built.

## Where each field is read from

| Field | Read from | What keeps it true |
|---|---|---|
| `layers` | the arch table's `Layer`, its order, and SPEC 2.2's label of each part (`SPEC.parts`) | `lunarlight-arch`'s placement and spec rules |
| `areas` | each page under `.docs/components/`, its name and its title; `moth` for Moth's pages | `docs.py`'s links from the pages' index |
| `modules[].layer`, `rank`, `role`, `adapterOf` | the crate's row in the arch table, which `tables.json` writes out for the kit | the placement rule, and the test that writes `tables.json` |
| `modules[].description` | the crate's `description` | crates.io refuses a crate with none |
| `modules[].needs` | the crate's dependencies on the workspace's crates that are not optional, for any target | the layer rule, which reads the same manifests |
| `modules[].features` | the crate's `[features]`, and the comment above each | cargo |
| `modules[].languages` | a package's directory under `packages/<language>/` with its manifest, and a binding's feature of the module's short name | the spec rule, which holds SPEC 2.3's table to both |
| `modules[].languages[].with` | the binding's features that turn the module on and are no module or layer | the carriers rule of the umbrella and the bindings |
| `modules[].docs` | the section ``## `<name>` `` of an area page; for an adapter, the section of its component's page that names it | no check: the first of the generator's, below |
| `modules[].examples` | each block of that section whose marker names a file, and the run of that file's lines the block is | `docs.py`, which fails a block that is no run of its file |
| `modules[].vectors` | the `.json` files below `vectors/<name>/` | the vector runners, which read the directory as it is |
| `hosts[].target` | the arch table's `TARGETS` | CI builds each host for its target |
| `hosts[].offers` | the hosts' pages, as prose | no check: the second of the generator's, below |
| `languages`, `registries` | the jobs of `release.yml` and their `registries` input | the release's dry run each night |
| `release` | the commit, its date, and the workspace's version | git |

A path in the file is from the repository's root and is read at
`release.commit`. An example is `path#L<first>-L<last>`: the lines the
page quotes, which the site cuts from the file at that commit.

## The generator

A command of `lunarlight-arch`, which reads the table, the manifests, the
packages and the bindings already. CI writes the file on each push and
holds it to the schema, and to the references the schema cannot check: each
layer, area, module, carrier and note it names is one it lists.

`release.yml` writes it from the tag, attests it as it does an archive, and
attaches it as `site.json`. The nightly run writes a `preview` from `main`,
with no tag, which is attached nowhere.

## Its checks

**A module the site cannot place is refused in its pull request.** The
arch rules fail a crate with no description, no row, no section of its own
on an area page, or, for an adapter, no mention on its component's page.
A crate of Moth names its page in its manifest, as
`[package.metadata.lunarlight] docs`, since Moth's pages go by subject.

**The hosts' offers are fields.** Each host crate holds `offers.json`, the
`offers` of the schema. The host's own test holds it to the `Runs` it
starts an application with, for jobs, queues, workflows, later work,
streams and packing. The arch rules hold each module an offer names to the
host's dependencies, optional ones included.

**The hosts' tables are written from those fields.** The table of
[hosts.md](../moth/hosts.md) and those of [moth-hosts.md](moth-hosts.md)
are written from `offers.json` and the notes' text, and a check fails
where a table differs, as `tables.json` is written and checked. Rewording a
note changes what a person reads, and nothing a checker decides.

**A pull request hears what the site relies on.** The site publishes
`uses.json`: the modules, items, vectors and docs pages it reads. CI reads
it, and a pull request whose `site.json` drops or renames one of them gets
a warning that names each. It never fails: the change may be right, and
the site is told before a release carries it.
