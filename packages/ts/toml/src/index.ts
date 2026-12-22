/**
 * A TOML file another program owns, read and edited a value at a time with every other character
 * as it was, as the Rust crate `lunarlight-toml` edits one.
 *
 * - {@link Toml} reads a TOML file's structure as a TOML reader does, a table or a key defined
 *   twice refused among it, and answers the value at a key path, the keys of a table, how many
 *   items an array holds and where a value is written. It sets a value at a key path, adds one
 *   where the file has none, takes one out, renames a key, pushes an item onto an array or an array
 *   of tables, clears a table, splices in another file's table with its own characters and writes
 *   a comment above a setting.
 * - A {@link Value} is of a type every language reads alike: text, an integer within 64 bits, a
 *   boolean, a list, or a table, written as a section of its own or in braces.
 * - {@link quoted} writes any text as a TOML basic string, on one line between double quotes, and
 *   {@link bare} reads a word written without quotes as the boolean or the integer it holds.
 * - {@link spelt} says what a word written without quotes is where it is spelt as TOML spells one,
 *   a {@link Spelt}: a boolean, an integer, a float, a date or a time. `Toml.spelling` holds every
 *   such value of a file to it, which reading leaves to the program the file is for.
 * - `TomlError.refused` reads a TOML reader's refusal of a program's own settings into the line,
 *   the column and the key path of the setting it is at, and its message into a {@link Reason};
 *   `TomlError.setting` goes the other way, for a setting the program refuses by a check of its
 *   own: from its key path to the place it is written. Each carries its reason's `fix`.
 * - A {@link TomlError} names its reason by the word every language uses, and never quotes the
 *   file. A file is read within {@link Limits}, or within any {@link Bounds}.
 */

export { MOST_DEPTH } from './document.ts';
export { type Kind, type Name, TomlError } from './error.ts';
export { Toml } from './file.ts';
export { type Bounds, BYTES, LINES, Limits } from './limits.ts';
export type { TomlReason as Reason } from './place.ts';
export { type Spelt, spelt } from './spelt.ts';
export { quoted, type TomlKind as ValueKind, TomlValue as Value } from './value.ts';
export { bare } from './walk.ts';
