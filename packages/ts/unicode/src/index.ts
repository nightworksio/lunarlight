// What Unicode says of a character, from one set of tables: the twin of the Rust crate
// `lunarlight-unicode`.
//
// A package that asks whether a character is a letter, one that asks what IDNA makes of it, and one
// that counts the clusters of a text read the same standard. An engine's own `\p{…}`,
// `Intl.Segmenter` and `toLowerCase` answer by the Unicode its runtime was built with, which is
// another in another runtime and another than the crate's. So the tables are here once, each a copy
// of a file of `crates/lunarlight-unicode/data` at the version `UNICODE` names, and every package
// asks its question of them. Each table is an export of its own, so a bundle carries those its
// readers ask alone.

export {
    capitalsOf,
    isAlphabetic,
    isAlphanumeric,
    isLowercase,
    isMark,
    isNumeric,
    isWordCharacter,
    smallLetter,
} from './class.ts';
export {
    ALPHABETIC,
    GRAPHEMES,
    IDNA,
    LOWERCASE,
    MARKS,
    NUMERIC,
    SMALL_LETTERS,
    UTS46,
    WIDTH,
    WORD,
} from './data.ts';
export { type Break, breakOf, clusters, count, endOf, ends } from './grapheme.ts';
export { after, Kinds, pointOf, runOf, Runs, wordsOf } from './runs.ts';
export { columns } from './width.ts';

/** The version of Unicode every table is read at, which the first line of each names too. */
export const UNICODE = '17.0.0';
