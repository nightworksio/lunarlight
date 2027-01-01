# The `codeowners` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md); how each forge
reads a CODEOWNERS file is in the crate doc of
[`lunarlight-codeowners`](../../crates/lunarlight-codeowners/README.md).

## The input

| Key | What it holds |
|-----|---------------|
| `forge` | `github`, `gitlab` or `forgejo`: whose reading of the file is asked for. |
| `file` | The CODEOWNERS file, as text. |
| `limits` | There where a case reads within limits other than the defaults, each key one of the limits below, the others their default. |
| `paths` | `owners/` only: the paths whose owners are asked, each relative to the root of the repository, without a leading `/`. |

| Limit | Default | What is past it |
|-------|---------|-----------------|
| `bytes` | 3145728 (3 MiB) | the file is refused: `too_long` |
| `lines` | 4000 | the file is refused: `too_many_lines` |
| `line_bytes` | 4096 | the line is skipped: `too_long` |
| `pattern_bytes` | 4096 | the line is skipped: `pattern_too_long`. A pattern is counted as a rule's `pattern` is below: without the `!` that negates it, and Forgejo's without the `\`s its words drop. |
| `owners` | 100 | the line is skipped: `too_many_owners` |
| `path_bytes` | 4096 | the path is refused: `path_too_long` |
| `compiled_line` | 262144 | Forgejo: the line is skipped: `compiled` |
| `compiled` | 16777216 | Forgejo: the file is refused: `compiled` |

A file is split into lines at each `\n`, a `\r` before it dropped, and a
line break that ends the file opens no line after it. A line's bytes are
counted without its line break.

## The kinds

A case's kind is told by its first directory, and the one below it names the
forge.

### `read/` and `compiled/`

`expect.ok` is what the forge reads from the file:

| Key | What it holds |
|-----|---------------|
| `rules` | Each line read as a rule, in the order of the file: its `line` (from 1), its `pattern` as written (Forgejo's with its escapes taken and a leading `!` dropped), whether it is `negated` (GitLab's exclusion, Forgejo's `!`), its `owners`, and on GitLab the name of its `section`, whether that section is `optional`, and the `approvals` it asks for. `section` is `null` on GitHub and Forgejo, `optional` is `false` and `approvals` is `0`. |
| `sections` | GitLab: each section in the order it is first opened, its `name` as the forge keeps it and whether it is `optional`. The first is always `codeowners`, the section before any heading. Empty on GitHub and Forgejo. |
| `skipped` | Each line the forge does not read as a rule, other than a blank line or a comment, in the order of the file: its `line` and its `reason`. |

An owner is its `kind` and the `owner` as the file names it, an `@` before
a name that Forgejo reads without one:

| Kind | What it is |
|------|------------|
| `user` | GitHub, Forgejo: `@login`. |
| `team` | GitHub, Forgejo: `@org/team`. |
| `name` | GitLab: `@name`, a user's or a group's, which only the forge can tell apart. |
| `group` | GitLab: `@group/subgroup`. |
| `role` | GitLab: `@@developer`, `@@maintainer` or `@@owner`, an `s` after it or not, in any case. |
| `email` | An email address. |

The reasons a line is skipped:

| Reason | Forge | The line |
|--------|-------|----------|
| `too_long` | all | is longer than `line_bytes`. |
| `too_many_owners` | all | names more owners than `owners`, before an inline comment on GitHub. On GitLab the owners are counted as found, each once, so one word may count as several; a heading whose default owners are more than `owners` is skipped too. |
| `negated` | GitHub | has a pattern starting with `!`. |
| `escaped_comment` | GitHub | has a pattern starting with `\#`. |
| `class` | GitHub | has a pattern holding a `[` with no `\` before it. |
| `escape` | GitHub | has a pattern holding a `\` before anything but a space, a tab, `\`, `#`, `[` or `]`. |
| `no_path` | GitHub | has a pattern with an empty segment, such as `/` or `a//b`. |
| `not_an_owner` | GitHub | names an owner that is no `@login`, `@org/team` or email address. |
| `no_owner` | Forgejo | has a pattern alone, or names no owner Forgejo reads. |
| `unclosed_heading` | GitLab | starts a heading, `[` or `^[`, that is not closed. |
| `replaced` | GitLab | has the pattern, as GitLab writes it, of a later entry of its section. |
| `regex` | Forgejo | has a pattern that is no regular expression, or one this reading does not take (`\p`, `\P` and the flags `x`, `u` and `R`). |
| `compiled` | Forgejo | has a pattern larger, compiled, than `compiled_line`. |
| `pattern_too_long` | all | has a pattern longer than `pattern_bytes`, or, on GitHub and GitLab, longer than 4096 bytes once written as a glob, such as GitHub's `**/` before a pattern that is not anchored. |
| `ends_reading` | Forgejo | is 64 KiB or longer, which ends Forgejo's reading of the file: it and every line after it are unread. |

The cases under `compiled/` set `compiled` or `compiled_line`, which are
counted in the size of a regular expression compiled by Rust's `regex`
crate. An implementation on another engine counts in its own measure and
does not cover `compiled/`.

The errors are `too_long`, `too_many_lines` and `compiled`.

### `owners/`

`expect.ok` holds the `skipped` lines, as above, and `paths`: for each path
asked, in order, the `lines` of the rules that decide its owners and its
`owners`, each once, in the order of those rules, or its `error`,
`path_too_long`. The rules that decide are:

- **GitHub**: the last rule whose pattern matches, or none.
- **GitLab**: in each section, none if an exclusion of the section matches,
  and else the last entry that does; the sections' rules together, in the
  order of the file.
- **Forgejo**: every rule whose pattern matches, and every negated rule
  whose pattern does not, in the order of the file.

A rule that decides may name no owners, so that the path has none, such as
GitHub's `/apps/github` after `/apps/ @octocat`.

### `write/`

`expect.ok.written` is the file written again as the forge read it, each
line ending in `\n`:

- each rule on a line of its own, in the order of the rules: a `!` where
  it is negated, its pattern as `read/` gives it, and each owner after a
  space, as the owner is written above;
- on Forgejo, a `\` before each `\`, `#` and space of a pattern or an
  owner, and on GitHub and GitLab a pattern as the file wrote it, escapes
  and all;
- on GitLab, a heading, `[Name]`, `^[Name]` for an optional section,
  `[Name][2]` for two approvals, before each entry under another than the
  entry before it, the section named as the forge keeps it, and the
  sections no entry is left in opened in their place: each before the
  first entry of a later section, and the rest after the last entry. The
  first heading of a section says what its first entry is under. A
  heading names no default owners, but for the one before an entry whose
  pattern ends in `\`, which names the entry's owners, as none can follow
  it on its line;
- ` #` after the last word where the forge would trim the end of the line
  away: on Forgejo a word that ends in a space, on GitLab a pattern that
  ends in a space or a NUL and names no owner.

Every case's file, of every kind, read again as written gives the same
rules, sections and owners of each path, and skips no line.

## Where the cases come from

The cases named `documented-example`, `syntax-examples`, `sections-readme`,
`section-headings`, `default-owners`, `regular-entries-and-sections`,
`duplicate-section-names`, `later-entry-wins`, `multiple-approvals`,
`exclusions*`, `escaped-spaces`, `unparsable-heading*`, `malformed-owners`,
`inaccessible-owners` and `roles` hold the examples of each forge's own
documentation, with paths chosen to tell its rules apart:

- GitHub: [About code owners](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners),
  the example file whole.
- GitLab: [Syntax of `CODEOWNERS` file](https://docs.gitlab.com/user/project/codeowners/reference/)
  and [Advanced `CODEOWNERS` configuration](https://docs.gitlab.com/user/project/codeowners/advanced/).
- Forgejo: [Pull requests and Git flow](https://forgejo.org/docs/latest/user/pull-requests-and-git-flow/),
  the example file whole. Its last line, `!README\.md User002`, is read as
  Forgejo reads it: its `\` is taken by the file's own escaping, so the
  regular expression is `README.md`, and its `.` is any character.

Where a forge's documentation and its own reading differ, the vectors hold
the reading. The other cases hold the edges of each reading: GitLab's
`fnmatch` classes and escapes, its section names and its owners found
anywhere in a line, Go's regular expressions as Forgejo compiles them, and
the limits.
