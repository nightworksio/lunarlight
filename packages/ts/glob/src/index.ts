/**
 * Globs over paths, `*`, `?` and `**`, matched in bounded time, what each wildcard took of a path,
 * and paths kept below their root, as the Rust crate `lunarlight-glob` answers them.
 *
 * A configuration names files by globs, an ownership file names the paths a team owns by them, and
 * a check of a signed token holds a claim such as `org/repo` to one. Each wants the same few
 * wildcards read the same way, and each is handed globs and paths it did not write, so the matcher
 * answers in time it can bound: a glob read with backtracking takes time that grows exponentially
 * with its stars.
 *
 * - {@link Glob} is a pattern over paths: `*` is any run of characters within a segment, `?` any
 *   one character of a segment, and a segment that is `**` alone any number of segments, as
 *   gitignore reads them. It knows the directory its paths are in ({@link Glob.base}) and how deep
 *   they go ({@link Glob.depth}).
 * - {@link Options} say how a glob is read: whether `**` crosses directories, whether the glob is
 *   kept below its root, whether it reads classes, escapes and named slots, whether `?` is a
 *   wildcard, whether a class written wrongly is refused, and whether it is read over a name, in
 *   which `/` is a character like any other; {@link Limits} raise or lower how long a glob may be,
 *   how long two may be that are compared, and how much of a path a slot takes.
 * - {@link Glob.overlaps} says whether one path matches two globs, worked out exactly up to a bound
 *   on the product of their lengths, past which it says they do, the cautious answer; and
 *   {@link Glob.literalCharacters} how many characters every path a glob matches holds.
 * - {@link Glob.couldMatch} says whether some path that begins as a text does could match, so that a
 *   walk passes over a directory that leads to none. The package reads no directory itself: a walker
 *   asks it of each directory before it enters it.
 * - {@link Glob.captures} says what each wildcard took of a path it matches, each taking as little
 *   as the rest of the glob lets it, the first first, and {@link Glob.capturesWith} holds each named
 *   slot, such as the `{locale}` of `lang/{locale}/*.php`, to a predicate the caller gives.
 * - {@link Glob.fill} writes a path back from what the wildcards took, each slot named in its
 *   values given a new one, and refuses a text a wildcard would not take.
 * - {@link staysBelow} says whether a path read from a directory stays in it.
 * - {@link keptBelow} answers the segments such a path keeps, its empty and `.` segments passed
 *   over, and holds what is kept to the same rule: `./C:x` is `C:x` without its `.`, a place on a
 *   drive, and is refused. What it answers, joined by `/`, it answers as itself.
 *
 * A refusal is a {@link GlobError}, which says why by its `kind` and holds a number at most.
 */

export { type Accepts, type Candidate, Capture, Captures, type Wildcard } from './captures.ts';
export { GlobError, type Kind } from './error.ts';
export { Glob, keptBelow, staysBelow } from './glob.ts';
export { Limits, MOST_BYTES, MOST_PRODUCT, MOST_SLOT, Options } from './options.ts';
