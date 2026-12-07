# nightworksio/lunarlight-codeowners

A CODEOWNERS file read as GitHub, GitLab and Forgejo read it, the owners
of a path, and each line the forge skips with its reason. Each forge reads
the same file name in its own dialect: GitHub's patterns follow gitignore
and the last matching line wins; GitLab's are Ruby's `fnmatch` in
sections, each section deciding on its own; Forgejo's, and Gitea's, are Go
regular expressions, every matching line applying. A tool that asks who
owns a path has to read the file as the forge does, or it names owners the
forge does not ask. It reads every file as the Rust crate
`lunarlight-codeowners` does, and the shared vectors in
`vectors/codeowners` hold both to that. It needs
`nightworksio/lunarlight-bytes`, `nightworksio/lunarlight-glob` and
`nightworksio/lunarlight-problem`.

```php
use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Owner;

$file = <<<'TEXT'
    *       @global-owner1 @global-owner2
    *.js    @js-owner #This is an inline comment.
    /build/logs/ @doctocat
    !/secret/ @nobody
    TEXT;
$read = Codeowners::read(Forge::GitHub, $file);
$owners = fn(string $path): array => array_map(
    static fn(Owner $owner): string => $owner->text(),
    $read->owners($path)->owners(),
);
$owners('src/app.js'); // ['@js-owner']
$owners('README.md'); // ['@global-owner1', '@global-owner2']
$owners('build/logs/today.log'); // ['@doctocat']
$read->skipped()[0]->line(); // 4
$read->skipped()[0]->reason()->kind(); // 'negated'
```

- `Codeowners::read` reads a file as a `Forge` reads it, into the `Rule`s
  it reads, GitLab's `Section`s, and each line it skips, `Skipped`, with
  its `Reason`. `Codeowners::with` reads it within other `Limits`.
- `Codeowners::owners` gives the rules that decide a path's owners, an
  `Ownership`, and through it each `Owner`, of its `OwnerKind`: `user`,
  `team`, `group`, `name`, `email` or `role`.
- `Forge::places` says where each forge looks for the file, and
  `Forge::named` finds a forge by the name a configuration writes.

## As each forge reads it

Each dialect is read as the forge's own reading of it is written, not only
as its documentation describes it, since the two differ:

- **GitHub**: a `/` first or within anchors a pattern at the root, and
  otherwise it matches at any depth; `**` is any directories; a `/` last
  takes everything within, a last segment `*` only the files directly
  within, and any other pattern the path it names and everything within.
  An inline `#` begins a comment. A line GitHub does not read is skipped
  whole: a pattern starting with `!` or `\#`, one holding `[` or `\`, and a
  line naming an owner that is no `@login`, `@org/team` or email.
- **GitLab**: a heading, `[Name]`, `^[Name]` (optional) or `[Name][2]`
  (two approvals), opens a section, which may name default owners;
  sections of one name, ignoring case, are one. In each section the last
  matching entry decides, unless an exemption, `!pattern`, of the section
  matches the path; every section applies. An entry with the same pattern
  as an earlier one of its section replaces it. Owners are found anywhere
  in the rest of the line, a comment included, as GitLab finds them:
  `@name`, `@group/subgroup`, `@@role` and email addresses. `\` escapes, so
  `path\ with\ spaces/` is one pattern, and `[...]` is a class.
- **Forgejo**: a `\` takes the next character into its word and is
  dropped, and an unescaped `#` ends the line, so a regular expression's
  own escape is written `\\`. The first word is matched between `^` and
  `$`, as Go reads it; `!` makes a rule apply to each path it does not
  match. Owners are `login` or `org/team`, an `@` before either or not, and
  a line naming none is skipped.

Whether an owner exists, and may review, is the forge's to say: this reads
what the file says.

## Bounded

A CODEOWNERS file is written by anyone who can push to its branch, so it
is read as a stranger's text, within `Limits`: a file of more than 3 MiB
or 4000 lines is refused whole, as reading part of one under "the last
match wins" gives owners the forge does not; a line of more than 4096
bytes or naming more than 100 owners is skipped. Every pattern is matched
in time linear in the path: GitHub's and GitLab's as
`nightworksio/lunarlight-glob` globs, and Forgejo's by an automaton of this
package's own that never backtracks, not by PCRE. It reads each Go
expression as the Rust `regex` crate reads the expression the crate writes
it as: `\d`, `\s`, `\w`, `\b` and the POSIX classes are ASCII, `.` and
`(?m)` know `\n` alone as a line's end, case is ignored by Unicode's simple
folding, and an expression nested more than 250 deep is refused.
A Forgejo expression's compiled size, which `compiledLine` and `compiled`
bound, is counted as 16 bytes for each instruction of that automaton.

A `CodeownersError` names its `kind()` (`too_long`, `too_many_lines`,
`compiled` or `path_too_long`, the same in every language) and its
`reason()`, holds numbers alone, and explains itself as a
`Lunarlight\Problem\Problem`. A reason quotes at most a word the line
writes as an owner or what is wrong with its expression, in Go's words or
Rust's, escaped as Rust's `escape_debug` escapes it. A file or a path that
is not UTF-8 is read with each piece that is none as U+FFFD, as Rust's
lossy reading reads it.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
