# @nightworksio/lunarlight-version

What a dependency bot's pull request proposes, read from its title: the
package, the version it goes from where the title says, and the version it
goes to, as the Rust crate `lunarlight-version` reads them, which the
shared vectors in `vectors/version/bump` hold. It needs nothing of Node's:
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

- Dependabot: `Bump x from a to b`, with ` in /dir` or ` in the y group`
  after it, and `Update x requirement from a to b`, whose requirements may
  hold a space.
- Renovate: `Update dependency x to v2`, and `Pin dependency x to 1.2.3`,
  with each manager's topic words left out of the package: `Rust crate`,
  `module`, `helm release` and `terraform` before it, and `action`,
  `Docker tag`, `Docker digest`, `digest` and `orb` after it.
- Snyk's `Upgrade` and `Security upgrade`, and the `Update … from … to`,
  `Update … to`, `to version` and `to latest version` forms of pyup,
  Scala Steward and Depfu.
- Tags in brackets, a conventional commit's type and a gitmoji may stand
  before the form, and ` in …`, ` (…)`, ` […]` and ` - …` after it. A
  keyword is read in either case, and white space as one space.
- A title that is no bot's is `undefined`: a group or a list of packages,
  a version with no digit, a version with a space outside a requirement,
  or a title longer than `MOST_TITLE_BYTES`, 1024 bytes of UTF-8. A `v`
  before a digit is left off a version, so `v2.0.1` and `2.0.1` are one.
