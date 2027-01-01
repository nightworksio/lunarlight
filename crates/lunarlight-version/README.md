# lunarlight-version

Layer 1, values: versions as four systems write them, read and ordered,
with an answer for two that cannot be told apart, the size of the step
between two, and the bump a dependency bot's title proposes.

Which of two versions is the later is a question asked of a package
registry, a container registry and a program's own build, and each
writes versions its own way: `1.0.0-rc.1` precedes `1.0.0` in `SemVer`,
`1.0rc1` does in PEP 440, and `4.0.15-ls123` is the same release as
`4.0.15` in a container image, built again.

Read the wrong way, a downgrade looks like an upgrade. So a version is
read in the `Scheme` its source writes, and two versions are ordered
only where that scheme orders them:

- `SemVer`: Semantic Versioning 2.0.0, strictly, as its grammar has it.
- `Composer`: a PHP package's version as Composer reads and normalizes
  it, `v1.2`, `1.0.0-beta2`, `2.x-dev`, and the branches `dev-main`.
- `Pep440`: a Python package's version, as PEP 440 writes it, every
  alternative spelling it allows included.
- `Tag`: an image tag, as registries write one, of at most
  `MOST_TAG_BYTES` characters of ASCII, and a version where it reads
  as one: digits joined by dots, an optional `v` before them and an
  optional suffix after a hyphen.

## Cannot tell

`Standing::Untellable` is an answer, not a failure: two versions of
different schemes, a tag that is not a version, a Composer branch, two
tags of one release built differently. Being wrong about which of two
versions is the later is the failure ordering exists to prevent, so
where a scheme gives no order none is guessed.

Who runs the image knows how its builder writes a tag. With the
`TagForm` they name, `{version}-ls{build}`, `Version::against_by` puts
two builds of one release in order: `4.0.15-ls123` before `4.0.15-ls124`.

A form may start with text of its own, `release-{version}`, and hold
several numbers, `{version}_v{version}-ls{build}`, ordered from the left;
`Version::step_by` is the size of the step between two such tags. A tag
that is not of the form, and a release's own beside a build of it, stay
untellable. A form of a suffix alone, `ls{build}`, is of no tag and is
refused.

Within one scheme the order is total where it answers: the same answer
read from the other side is reversed, and earlier than something earlier
is earlier.

## The size of a step

`Step` names the part of the version that moved, the first that
differs: the epoch, the first number, the second, any after it, a
pre-release, a post-release, or only the build.

An operator weighing an update weighs that: a first-number change is
where a project puts the work that breaks configurations, and the
numbers behind it are where it puts the work that does not.

It is read as written; whether `0.1` to `0.2` breaks things, as a
project before 1.0 may treat it, is the caller's to decide.

## A bot's title

`Bump::read` reads what a dependency bot's pull request proposes from
its title: the package, the version it goes from where the title says,
and the one it goes to, from Dependabot's `Bump serde from 1.0.1 to
1.0.2`, Renovate's `Update dependency left-pad to v2.0.1` and the forms
of the bots beside them.

A title that is no bot's is `None`, never an error, and `Bump::step`
reads the two versions in a scheme the caller names, for the size of the
step, or `Bump::size` as plain numbers where the scheme is not known.

`Bumps::read` reads every package a bot's commit message bumps, from
its text and from the metadata block Dependabot appends, says where
the two disagree, and counts what it leaves out: `Bumps::complete` is
false where a package the message names is not among those read, so a
caller judging every package refuses the message rather than judge it
by the rest.

A bot the crate does not know is read by a `BumpPattern` a program's
configuration writes, `deps: {package} {from} -> {to}`, into the same
`Bump`; `Bump::read_with` reads a title by a configuration's
patterns first and by the bots' forms after them. A pattern that is not
one is refused with a `PatternError`, which names what is wrong.

## Bounds

A version is read only within `Limits`: no more than 256 bytes by
default, as npm reads one. A number past what the scheme's own readers
hold is refused rather than rounded.

With the `problem` feature, which is off by default, `Error`,
`PatternError` and `TagFormError` explain themselves as a
`lunarlight_problem::Problem`.

```rust
use lunarlight_version::{Limits, Scheme, Standing, Step, TagForm, Version};

let read = |scheme, text| Version::read(scheme, text, &Limits::default());
let candidate = read(Scheme::SemVer, "1.0.0-rc.1")?;
let release = read(Scheme::SemVer, "1.0.0")?;
assert_eq!(candidate.against(&release), Standing::Earlier);
assert_eq!(candidate.step(&release), Step::PreRelease);

let rebuilt = read(Scheme::Tag, "4.0.15-ls124")?;
let built = read(Scheme::Tag, "4.0.15-ls123")?;
assert_eq!(rebuilt.against(&built), Standing::Untellable);
assert_eq!(rebuilt.step(&built), Step::Build);

let form = TagForm::new("{version}-ls{build}").unwrap();
assert_eq!(rebuilt.against_by(&built, &form), Standing::Later);

let python = read(Scheme::Pep440, "1.0.0")?;
assert_eq!(python.against(&release), Standing::Untellable);
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
