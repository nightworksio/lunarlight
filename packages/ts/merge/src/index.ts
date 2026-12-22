/**
 * A three-way merge of two maps by their keys, and of two texts by their lines, each with its
 * conflicts named, as the Rust crate `lunarlight-merge` merges them; the shared vectors in
 * `vectors/merge` hold both to that.
 *
 * Two copies of one thing are changed apart, and are to be one again. What both started from tells
 * a change from what was always so, and that is all a merge needs: what one side changed is taken,
 * and what both changed to something else is a conflict for somebody to settle. Nothing is guessed.
 *
 * - {@link merge} merges two maps over the map both started from, key by key, into a
 *   {@link Merged}: every key that is settled, and a {@link Conflict} for each that is not. A
 *   {@link Judge} says what a change is, and {@link EQUAL} is the judge of values of JSON.
 * - {@link mergeText} merges two texts over the text both started from, line by line, into a
 *   {@link TextMerge} of {@link Hunk}s, within {@link Limits}. `TextMerge.written` writes it with
 *   each conflict between {@link Markers}, as `git` does. Texts past a limit are a
 *   {@link MergeError}, and nothing coarser is tried in their place.
 */

export { KINDS, MergeError, type Reason, VERSIONS, type Version, says } from './error.ts';
export {
    CONFLICTS,
    type Conflict,
    type ConflictKind,
    EQUAL,
    type Judge,
    type Merged,
    SIDES,
    type Side,
    merge,
} from './keyed.ts';
export { Limits, MOST_EDITS, MOST_LINES } from './limits.ts';
export {
    type Hunk,
    MARKER_BASE,
    MARKER_END,
    MARKER_OURS,
    MARKER_THEIRS,
    MARKERS,
    type Markers,
    TextMerge,
    type TextOptions,
    mergeText,
} from './text.ts';
