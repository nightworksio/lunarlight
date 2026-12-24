/**
 * The known name a misspelt one most likely meant, within a budget of edits, and a name split into
 * its words and written in a case, as the Rust crate `lunarlight-named` answers each.
 *
 * A tool that refuses a name it does not know helps most by saying which known name was meant. The
 * shared vectors of `vectors/named/` hold this package and the crate to one answer.
 *
 * - {@link nearest}, the known name fewest edits from a misspelt one within a {@link Budget}, each
 *   counted in characters, ASCII's letters alone compared without their case, of equals one the
 *   misspelt name begins winning, and then the first listed.
 * - {@link edits}, the Levenshtein distance of two texts, in characters, and {@link within}, the
 *   distance of two texts already split into characters where it is at most a bound.
 * - {@link words} and {@link cased}: a name split into words and joined in any {@link Casing}, by
 *   one rule for acronyms and digits, so a package that writes a name and one that asks whether a
 *   text is a name split it the same way; and {@link between}, what a casing puts between two
 *   words, for a caller that adds a word to a name that is cased.
 */

export { between, CASINGS, type Casing, cased, words } from './casing.ts';
export { Budget, edits, nearest, within } from './nearest.ts';
