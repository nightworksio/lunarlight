/**
 * YAML a stranger wrote, read within bounds into the values the core schema of YAML 1.2 says it
 * holds, as the Rust crate `lunarlight-yaml` reads it.
 *
 * - {@link read} reads the one document of a text into a {@link Document}, and {@link readAll}
 *   every document of a stream.
 * - A {@link Node} is a value and where it starts in the text: a {@link Value} is a null, a
 *   boolean, an integer as a `bigint`, a float as a `number`, text, a {@link Sequence} or a
 *   {@link Mapping}. Text is written in a {@link Style}, and {@link Node.textAt} finds where its
 *   own text starts, past its anchor and its tag.
 * - {@link Options} hold the bounds: the {@link Limits} on the bytes and the depth, and the number
 *   of values; and whether a tag is taken, what a plain `<<` key is, as {@link MergeKeys} says, and
 *   which readers an edit quotes a text for, as {@link Quoting} says.
 * - A {@link Yaml} is a file read once and edited a value at a time, with every other byte of the
 *   text as it was, comments and blank lines among them: {@link Yaml.set} writes a {@link Scalar} at
 *   a path, or a {@link Tree} of sequences and mappings of them, {@link Yaml.put} adds the keys on the
 *   way that a block mapping does not have, {@link Yaml.putAt} before a member it names, and
 *   {@link Yaml.push}, {@link Yaml.insertAt} and {@link Yaml.removeAt} add an item to a sequence and
 *   take one out in the same way.
 * - A {@link YamlError} names its reason by the word every language uses, with the byte and the
 *   line it is at, and never quotes the document.
 */

export {
    Document,
    Key,
    type Kind,
    Mapping,
    Node,
    Sequence,
    type Style,
    type Value,
} from './document.ts';
export { type Reason, YamlError } from './error.ts';
export { Yaml } from './file.ts';
export {
    BYTES,
    DEPTH,
    Limits,
    MERGE_KEYS,
    type MergeKeys,
    Options,
    QUOTING,
    type Quoting,
    read,
    readAll,
    VALUES,
} from './read.ts';
export { type Scalar, Tagged } from './spell.ts';
export type { Tree } from './tree.ts';
