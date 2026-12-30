# @nightworksio/lunarlight-version

What a dependency bot's pull request proposes, read from its title: the
package, the version it goes from where the title says, and the version it
goes to, by the bots' forms or by a pattern a configuration writes, the
size of the bump, and every package its commit message bumps.

It reads them as the Rust crate `lunarlight-version` reads them, which the
shared vectors in `vectors/version/bump`, `vectors/version/pattern` and
`vectors/version/message` hold. It needs nothing of Node's: it runs in a
Worker as it does in Node. The crate's readers and order of versions in a
scheme are Rust's alone.

```ts
import { readBump } from '@nightworksio/lunarlight-version';

readBump('build(deps): Bump serde from 1.0.1 to 1.0.2 in /web');
// { package: 'serde', from: '1.0.1', to: '1.0.2' }
readBump('chore(deps): update Rust crate jiff to v0.3');
// { package: 'jiff', from: undefined, to: '0.3' }
readBump('Bump the actions group with 2 updates'); // undefined
readBump('Update README to v2 format'); // undefined
```

- Dependabot: `Bump x from a to b`, followed by a space and `in /dir` or
  `in the y group`, and `Update x requirement from a to b`, whose
  requirements may hold a space.
- Renovate: `Update dependency x to v2`, and `Pin dependency x to 1.2.3`,
  with each manager's topic words left out of the package: `Rust crate`,
  `module`, `helm release` and `terraform` before it, and `action`,
  `Docker tag`, `Docker digest`, `digest` and `orb` after it.
- Snyk's `Upgrade` and `Security upgrade`, and the `Update … from … to`,
  `Update … to`, `to version` and `to latest version` forms of pyup,
  Scala Steward and Depfu.
- Tags in brackets, a conventional commit's type and a gitmoji may stand
  before the form, and a space and `in …`, `(…)`, `[…]` or `- …` after
  it. A keyword is read in either case, and white space as one space.
- A title that is no bot's is `undefined`: a group or a list of packages,
  a version with no digit, a version with a space outside a requirement,
  or a title longer than `MOST_TITLE_BYTES`, 1024 bytes of UTF-8. A `v`
  before a digit is left off a version, so `v2.0.1` and `2.0.1` are one.

## A pattern a configuration writes

```ts
import { BumpPattern, bumpSize, readBump } from '@nightworksio/lunarlight-version';

const own = [new BumpPattern('deps: {package} {from} -> {to}')];
const bump = readBump('deps: serde 1.0.1 -> v1.1.0', own);
// { package: 'serde', from: '1.0.1', to: '1.1.0' }, or undefined where no pattern reads it
if (bump !== undefined) {
    bumpSize(bump); // 'minor'
}
new BumpPattern('Bump {to}'); // throws PatternError, kind 'no_package'
```

A bot `readBump` does not know is read by a `BumpPattern`: `{package}`,
`{from}` and `{to}` stand for what they name, `*` for any run of
characters, and every other character for itself, ASCII letters in either
case.

A pattern matches only a whole title, each part from the first taking the
shortest run that lets the rest match, and a version the whole run up to
white space, a `v` before a digit left off. `to` is `undefined` where the
pattern names no `{to}`. `readBump(title, patterns)` reads a title by the
patterns first and by the bots' forms after them.

A pattern longer than `MOST_PATTERN_BYTES`, 1024 bytes of UTF-8, is
refused as `too_long`; then one that leaves a `{` open as `unclosed`,
names another placeholder as `unknown`, names one twice as `repeated`, or
names no `{package}` as `no_package`, each a `PatternError` whose
`placeholder` names the one it is about.

`bumpSize` reads a bump's two versions as one to three numbers joined by
dots, for a caller that does not know their scheme: `major`, `minor` or
`patch`, the first that moved, a missing number read as zero, or `same`;
`undefined` for a pre-release, a requirement, a fourth number, or a bump
that says no version it goes from.

## A commit message

```ts
import { readBumps } from '@nightworksio/lunarlight-version';

readBumps(message);
// { group: 'cargo', declared: 2, updates: [
//   { bump: { package: 'serde', from: '1.0.1', to: '1.0.2' },
//     dependencyType: 'direct:production',
//     updateType: 'version-update:semver-patch',
//     group: 'cargo', evidence: 'both' }, … ], leftOut: 0 }
```

`readBumps` reads Dependabot's message into every package it bumps:

- the lines ``Updates `x` from a to b`` of a group;
- the sentence `Bumps [x](…) from a to b.` of a single update;
- the `updated-dependencies:` block after a `---` line, read as the few lines
  Dependabot writes and never as YAML.

Each update's `evidence` says which of the two names it: `text`, `metadata`
(with no version it goes from, and none it goes to where the block says
none that reads), `both`, or `text_over_metadata`, where the two give
different versions and the text's stand. `semverStep(update)` reads its
`update-type` as `major`, `minor` or `patch`.

The subject must be a bot's too, a title `readBump` reads, a group's title,
or the packages the body names and no other. One package alone (`Bump x`, as
Dependabot titles a group of one update) is read only where the text and the
block both name it. `declared` keeps the greatest count the title or a
`Bumps the x group with N updates` line gives.

Any other message is `undefined`, so is one longer than `MOST_MESSAGE_BYTES`,
262144 bytes of UTF-8, and no more than `MOST_UPDATES`, 256, are kept.

## What is left out

A rule that judges every package a bot bumps is wrong where one is
missing. So nothing that names a package is passed over:

- a title the text does not say is an update of its own, so a title's
  major is never judged by the body's patch;
- a sentence of the text whose versions do not read keeps its package with
  none, beside anything else that names it;
- a block no `...` closes ends at the first line that is none of its, which
  is read as text, and an indented list is read as entries.

`leftOut` counts what names a package `updates` does not hold: an entry of
no name, an entry or a sentence whose name is no package's, a second name
in one entry, a name outside every entry or every block (after a blank, a
comment, a tab or a lone `-` ends one early), and any past `MOST_UPDATES`.
So does a package that only a group's line, its table or a sentence cut
short names.

```ts
import { bumpsComplete, readBumps } from '@nightworksio/lunarlight-version';

const bumps = readBumps(message);
const judged = bumps !== undefined && bumpsComplete(bumps);
```

`bumpsComplete` is false where anything is left out or the message
declares more updates than there are packages kept, each name once, as
Dependabot counts them. A name counts once however it is spelled, in any
case and with `-`, `_` or `.` alike. Ask it before judging a message by
its updates.

## The runtime's Unicode

A package's name is made small by the runtime's own `toLowerCase`, by the
Unicode the engine was built with, where the Rust crate maps case by its
toolchain's. Case mapping is left to the runtime, which a table of its
own would make large.

A runtime whose Unicode is older than the unicode crate's, 17.0.0, can
answer otherwise of a character a later version added.
`tools/runtime.test.ts` fails on such a runtime.
