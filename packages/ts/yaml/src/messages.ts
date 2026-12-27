// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * YAML is a way to write settings as text.
 *
 * `yaml.kind.syntax`
 */
export function kindSyntax(): said.Message {
    return new said.Message('yaml.kind.syntax', 'the text is not YAML');
}

/**
 * YAML is a way to write settings as text. A document is one whole of it, and a text may hold several.
 *
 * `yaml.kind.empty`
 */
export function kindEmpty(): said.Message {
    return new said.Message('yaml.kind.empty', 'the text holds no document');
}

/**
 * YAML is a way to write settings as text. A document is one whole of it, and a text may hold several.
 *
 * `yaml.kind.documents`
 */
export function kindDocuments(): said.Message {
    return new said.Message('yaml.kind.documents', 'the text holds more than one document');
}

/**
 * A tag says of what type a value is, such as !!str.
 *
 * `yaml.kind.tag`
 */
export function kindTag(): said.Message {
    return new said.Message('yaml.kind.tag', 'a value is written with a tag');
}

/**
 * A mapping is a list of keys, each with a value. A merge key takes the keys of another mapping in.
 *
 * `yaml.kind.merge_key`
 */
export function kindMergeKey(): said.Message {
    return new said.Message('yaml.kind.merge_key', 'a mapping has a merge key');
}

/**
 * A mapping is a list of keys, each with a value. A scalar is one value, such as a text or a number.
 *
 * `yaml.kind.key`
 */
export function kindKey(): said.Message {
    return new said.Message('yaml.kind.key', 'a key is not a scalar');
}

/**
 * A mapping is a list of keys, each with a value.
 *
 * `yaml.kind.duplicate_key`
 */
export function kindDuplicateKey(): said.Message {
    return new said.Message('yaml.kind.duplicate_key', 'a mapping has a key twice');
}

/**
 * An anchor names a value, and an alias stands for the value so named.
 *
 * `yaml.kind.alias`
 */
export function kindAlias(): said.Message {
    return new said.Message('yaml.kind.alias', 'an alias names the value it is inside');
}

/**
 * YAML is a way to write settings as text. An integer is a whole number.
 *
 * `yaml.kind.overflow`
 */
export function kindOverflow(): said.Message {
    return new said.Message('yaml.kind.overflow', 'an integer is larger than 64 bits hold');
}

/**
 * YAML is a way to write settings as text.
 *
 * `yaml.kind.too_large`
 */
export function kindTooLarge(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('yaml.kind.too_large', `the text is longer than ${limit} byte`, given);
    }
    return new said.Message('yaml.kind.too_large', `the text is longer than ${limit} bytes`, given);
}

/**
 * An anchor names a value, and an alias stands for the value so named.
 *
 * `yaml.kind.too_deep`
 */
export function kindTooDeep(limit: number | bigint): said.Message {
    return new said.Message('yaml.kind.too_deep', `the text nests deeper than ${limit} once its aliases are expanded`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/**
 * An anchor names a value, and an alias stands for the value so named.
 *
 * `yaml.kind.too_many`
 */
export function kindTooMany(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('yaml.kind.too_many', `the text holds more than ${limit} value once its aliases are expanded`, given);
    }
    return new said.Message('yaml.kind.too_many', `the text holds more than ${limit} values once its aliases are expanded`, given);
}

/**
 * An anchor names a value, and an alias stands for the value so named.
 *
 * `yaml.kind.too_long`
 */
export function kindTooLong(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('yaml.kind.too_long', `the values say more than ${limit} byte once the aliases are expanded`, given);
    }
    return new said.Message('yaml.kind.too_long', `the values say more than ${limit} bytes once the aliases are expanded`, given);
}

/**
 * The path names a setting in the file by the keys that lead to it.
 *
 * `yaml.kind.no_path`
 */
export function kindNoPath(): said.Message {
    return new said.Message('yaml.kind.no_path', 'the path names no value');
}

/**
 * The path names a setting in the file by the keys that lead to it.
 *
 * `yaml.kind.mismatch`
 */
export function kindMismatch(): said.Message {
    return new said.Message('yaml.kind.mismatch', 'the path steps into a value of another kind');
}

/**
 * The path names a setting in the file by the keys that lead to it. A sequence is a list. A mapping is a list of keys, each with a value.
 *
 * `yaml.kind.not_scalar`
 */
export function kindNotScalar(): said.Message {
    return new said.Message('yaml.kind.not_scalar', 'the path names a sequence or a mapping');
}

/**
 * The path names a setting in the file by the keys that lead to it. An anchor names a value, and an alias stands for the value so named.
 *
 * `yaml.kind.shared`
 */
export function kindShared(): said.Message {
    return new said.Message('yaml.kind.shared', 'the path reaches its value through an alias or an anchor');
}

/**
 * A mapping is a list of keys, each with a value. A flow mapping is one written between braces.
 *
 * `yaml.kind.flow`
 */
export function kindFlow(): said.Message {
    return new said.Message('yaml.kind.flow', 'a key would be added to a flow mapping');
}

/**
 * An item is one of a list in the file.
 *
 * `yaml.kind.layout`
 */
export function kindLayout(): said.Message {
    return new said.Message('yaml.kind.layout', 'the item cannot be added or taken out with the rest as it is');
}
