# @nightworksio/lunarlight-version

What a dependency bot's pull request proposes, read from its title: the
package, the version it goes from where the title says, and the version it
goes to, and every package its commit message bumps, as the Rust crate `lunarlight-version` reads them, which the
shared vectors in `vectors/version/bump` and `vectors/version/message` hold. It needs nothing of Node's:
it runs in a Worker as it does in Node. The crate's readers and order of
versions are Rust's alone.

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

## A commit message

```ts
import { readBumps } from '@nightworksio/lunarlight-version';

readBumps(message);
// { group: 'cargo', declared: 2, updates: [
//   { bump: { package: 'serde', from: '1.0.1', to: '1.0.2' },
//     dependencyType: 'direct:production',
//     updateType: 'version-update:semver-patch',
//     group: 'cargo', evidence: 'both' }, … ] }
```

`readBumps` reads Dependabot's message into every package it bumps: the
lines ``Updates `x` from a to b`` of a group, the sentence
`Bumps [x](…) from a to b.` of a single update, and the
`updated-dependencies:` block after a `---` line, read as the few lines
Dependabot writes and never as YAML. Each update's `evidence` says which of
the two names it: `text`, `metadata` (with no version it goes from),
`both`, or `text_over_metadata`, where the two give different versions and
the text's stand. The subject must be a bot's too, a title `readBump`
reads, a group's title (`declared` keeps its count) or a list of the
packages the body names. Any other message is `undefined`, so is one
longer than `MOST_MESSAGE_BYTES`, 262144 bytes of UTF-8, and no more than
`MOST_UPDATES`, 256, are kept.
