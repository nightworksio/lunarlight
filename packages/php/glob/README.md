# nightworksio/lunarlight-glob

Globs over paths, `*`, `?` and `**`, matched in bounded time, and paths
kept below their root. A configuration names files by globs, an ownership
file names the paths a team owns by them, and a check of a signed token
holds a claim such as `org/repo` to one; each is handed globs and paths it
did not write, and a glob read with backtracking takes time that grows
exponentially with its stars. It reads every glob as the Rust crate
`lunarlight-glob` does, and the shared vectors in `vectors/glob` hold both
to that. It needs `nightworksio/lunarlight-bytes`.

```php
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\Options;

$rust = Glob::new('src/**/*.rs');
$rust->matches('src/lib.rs'); // true
$rust->matches('src/glob/tests.rs'); // true
$rust->matches('tests/vectors.rs'); // false
$rust->base(); // 'src'

$claim = Glob::with('org/*', Options::new()->deep(false));
$claim->matches('org/repo'); // true
$claim->matches('org/repo/fork'); // false

Glob::staysBelow('a/../b'); // throws a GlobError of kind `parent`
```

- `Glob` is a pattern over paths: `*` is any run of characters within a
  segment, `?` any one character of a segment, and a segment that is `**`
  alone any number of segments, as gitignore reads them. A path is matched
  whole and as it is written: segments are parted by `/`, case counts, a
  leading `.` is a character like any other, and nothing is normalised. It
  knows the directory its paths are in (`base`) and how deep they go
  (`depth`, null where a `**` lets them go any depth), where a walk starts
  and stops, and whether it holds no wildcard (`isLiteral`).
- `Options` say how a glob is read: whether `**` crosses directories
  (`deep`), which a pattern over a claim does not want; whether the glob is
  kept below its root (`confined`); and whether `[a-z]` and `[!.]` are
  classes (`classes`) and `\*` an escaped star (`escapes`). Classes and
  escapes are off unless asked for, so that `[`, `]`, `\`, `!` and `{`
  stand for themselves and a glob keeps its meaning whoever reads it. A
  choice, `{a,b}`, is never read.
- `Glob::staysBelow` says whether a path read from a directory stays in
  it: relative, parted by `/`, with no `\` and no `..` segment. It throws
  a `GlobError` where it does not.

A glob holds at most 4096 bytes (`Glob::MOST_BYTES`). Matching never
backtracks: it walks the path once, keeping every place in the glob the
path so far can have reached, so it takes time in proportion to the
glob's length times the path's, whatever the glob holds. A `GlobError`
names its `kind()` (`too_long`, `absolute`, `parent` or `backslash`, the
same in every language) and its `reason()`, and holds a number at most,
never the text. A glob or a path that is not UTF-8 is read with each piece
that is none as U+FFFD, as Rust's lossy reading reads it.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
