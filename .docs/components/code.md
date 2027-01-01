---
goal: Work with code
---

# Code and repositories

What a tool that works in a repository needs: facts about the source,
who owns a path, the CI it runs in, versions, and one command for a
project's quality gate.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`facts`](#facts) | facts about source code, read by a real parser per language | yes | | |
| [`directive`](#directive) | a tool's ignore and disable directives in comments, and the lines each covers | yes | | |
| [`codeowners`](#codeowners) | a CODEOWNERS file read as each forge reads it | yes | yes | |
| [`ci`](#ci) | the CI a job runs in, its log commands, its ID token | yes | yes | yes |
| [`version`](#version) | versions of four systems read, ordered and stepped | yes | | yes |
| [`check`](#check) | `lunarlight-check`, a project's quality gate as one command | yes | | |

## `facts`

Text nobody translated, calls a layer may not make, strings that look
like secrets: each found by a real parser of the language, in one model
of facts.

<!-- from: crates/lunarlight-facts/src/lib.rs -->

```rust
use lunarlight_facts::{Position, php};

let facts = php::read("<h1>Cart</h1>\n<?= __('cart.title') ?> <?= 'Pay' ?>");

// Text that reaches the reader and that no call has translated.
let shown = facts.strings.iter().filter(|text| text.position == Position::Output);
let found: Vec<_> = shown.map(|text| (text.text.value(), text.at.position.line)).collect();
assert_eq!(found, [(Some("Cart"), 1), (Some("Pay"), 2)]);
```

See the [crate README](../../crates/lunarlight-facts/README.md),
[the spec](../spec/l2-text.md) and
[ADR-0005](../adr/0005-parsers-for-source-code-facts.md).

## `directive`

A linter's `// lint-ignore-next-line a -- why`, a region from a disable
to its enable, a file let be: what each covers, and which cover nothing.

<!-- from: crates/lunarlight-directive/src/lib.rs -->

```rust
use lunarlight_directive::{Comment, Covers, Nothing, resolve};

// `a(); // lint-ignore` on line 1, and a region that is never closed.
let comments = [
    Comment { text: " lint-ignore", first: 1, last: 1, trailing: true },
    Comment { text: " lint-disable b -- generated", first: 3, last: 3, trailing: false },
    Comment { text: " lint-enable c", first: 4, last: 4, trailing: false },
];
let reaches = resolve("lint", comments, 6);
assert_eq!(reaches[0].covers, Covers::Lines { first: 1, last: 1, rules: vec![] });
let rules = vec![("b".to_owned(), None)];
assert_eq!(reaches[1].covers, Covers::Unclosed { first: 3, rules });
assert_eq!(reaches[2].covers, Covers::Nothing(Nothing::Unmatched));
```

See the [crate README](../../crates/lunarlight-directive/README.md) and
[the spec](../spec/l1.md).

## `codeowners`

The owners of a path, as GitHub, GitLab or Forgejo reads the file, and
each line the forge skips, with why:

<!-- from: crates/lunarlight-codeowners/src/lib.rs -->

```rust
let read = Codeowners::read(Forge::GitHub, file)?;
let owners = |path| -> Result<Vec<String>, lunarlight_codeowners::Error> {
    let ownership = read.owners(path)?;
    Ok(ownership.owners().iter().map(|owner| owner.to_string()).collect())
};
assert_eq!(owners("src/app.js")?, ["@js-owner"]);
assert_eq!(owners("README.md")?, ["@global-owner1", "@global-owner2"]);
assert_eq!(owners("build/logs/today.log")?, ["@doctocat"]);
assert_eq!(read.skipped()[0].line(), 4);
assert_eq!(read.skipped()[0].reason().kind(), "negated");
```

In PHP each part of a file is an object, and a `Reason` a case:

<!-- from: bindings/php/tests/CodeownersClassesTest.php -->

```php
$ownership = $read->owners('src/app.js');
self::assertSame(['@acme/web', 'docs@example.com'], array_map(strval(...), $ownership->owners()));
self::assertSame('*.js', $ownership->rules()[0]->pattern);
```

See the [crate README](../../crates/lunarlight-codeowners/README.md) and
[the spec](../spec/l2-text.md).

## `ci`

Which CI a job runs in, from its variables; what it writes to the log
with nothing in it read as a command; and the run's ID token:

<!-- from: crates/lunarlight-ci/src/command.rs -->

```rust
use lunarlight_ci::{Annotation, Level};

let annotation = Annotation::new(Level::Error, "50% left\n::error::forged")
    .title("lint: a, b")
    .file("src/app.rs")
    .line(3);
assert_eq!(
    annotation.to_string(),
    "::error title=lint%3A a%2C b,file=src/app.rs,line=3::50%25 left%0A::error::forged"
);
```

A secret is masked line by line, as the runner reads a mask:

<!-- from: crates/lunarlight-ci/src/command.rs -->

```rust
use lunarlight_ci::masks;
use lunarlight_secret::Secret;

let key = Secret::new("first line\nsecond line".to_owned());
let masks: Vec<String> = masks(&key).iter().map(|mask| mask.expose().clone()).collect();
assert_eq!(
    masks,
    ["::add-mask::first line%0Asecond line", "::add-mask::first line", "::add-mask::second line"]
);
```

In PHP a job finds its ID token among its variables, or asks its CI for
one with the application's own client:

<!-- from: bindings/php/tests/CiClassesTest.php -->

```php
$asking = Asking::github(new Secret(self::URL), new Secret('an-invented-request-token'));
$refused = Printing::thrown(static fn(): mixed => $asking->read(
    new Response(403, new Headers(), 'the job has no id-token permission'),
));
```

Also here: GitHub Actions' cache and artifacts, and a workflow file
read. See the [crate README](../../crates/lunarlight-ci/README.md) and
[the spec](../spec/l2-forge.md).

## `version`

SemVer, Composer, PEP 440 and a container tag's versions, ordered, with
an answer for two that cannot be told apart:

<!-- from: crates/lunarlight-version/src/lib.rs -->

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
```

It also reads the bump a dependency bot's title proposes. See the
[crate README](../../crates/lunarlight-version/README.md),
[the spec](../spec/l1-names.md) and [`vectors/version`](../../vectors/version).

## `check`

The quality baseline of a project that builds on Lunarlight, as one
command, each tier the kit's reusable workflow of the same name:

```text
lunarlight-check <tier> [--manifest <file>] [--sarif <file>] [--code-quality <file>] [--timeout <seconds>] [--language <language>] [<option>...]
```

The tiers are `smoke`, `test`, `coverage`, `mutants`, `fuzz`,
`supply-chain`, `secrets`, `vectors` and `messages`, and `install` sets up the tools
they need.

[The CI guide](../guides/ci-baseline.md) shows a project's
workflows calling them, and [the release train](../guides/release-train.md)
how a release is cut from the newest green commit. See the
[crate README](../../crates/lunarlight-check/README.md).
