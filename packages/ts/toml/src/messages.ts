// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** TOML is a way to write settings as text, a setting on each line. */
export function kindTooLarge(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('toml.kind.too_large', `the file is longer than ${limit} byte`, given);
    }
    return new said.Message('toml.kind.too_large', `the file is longer than ${limit} bytes`, given);
}

/** TOML is a way to write settings as text, a setting on each line. */
export function kindTooManyLines(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('toml.kind.too_many_lines', `the file has more than ${limit} line`, given);
    }
    return new said.Message('toml.kind.too_many_lines', `the file has more than ${limit} lines`, given);
}

/** A list holds values in order, and a table is a group of settings under one name. */
export function kindTooDeep(limit: number | bigint): said.Message {
    return new said.Message('toml.kind.too_deep', `lists and tables are nested deeper than ${limit}`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/** The path names a setting in the file by the keys that lead to it. */
export function kindNoPath(): said.Message {
    return new said.Message('toml.kind.no_path', 'the path names no value');
}

/** The path names a setting in the file by the keys that lead to it. */
export function kindMismatch(): said.Message {
    return new said.Message('toml.kind.mismatch', 'the path steps into a value of another kind');
}

/** A table is a group of settings under one name. A key is the name of a setting. */
export function kindKeyExists(): said.Message {
    return new said.Message('toml.kind.key_exists', 'the table has that key already');
}

/** A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it. */
export function kindNoSource(): said.Message {
    return new said.Message('toml.kind.no_source', 'the path in the file to take from names no value');
}

/** A section of another file is taken into this one. The path names a setting in that file by the keys that lead to it. */
export function kindSourceMismatch(): said.Message {
    return new said.Message('toml.kind.source_mismatch', 'the path in the file to take from steps into a value of another kind');
}

/** TOML is a way to write settings as text, a setting on each line. */
export function reasonToml(): said.Message {
    return new said.Message('toml.reason.toml', 'the TOML reader refuses the file');
}

/** TOML is a way to write settings as text, a setting on each line. */
export function reasonRefusedSetting(): said.Message {
    return new said.Message('toml.reason.refused_setting', 'the program refuses the setting');
}

/** A key is the name of a setting. */
export function reasonDuplicateKey(): said.Message {
    return new said.Message('toml.reason.duplicate_key', 'a key is written twice');
}

/** TOML is a way to write settings as text, a setting on each line. */
export function reasonUnknownField(): said.Message {
    return new said.Message('toml.reason.unknown_field', 'a setting is not one that is read');
}

/** TOML is a way to write settings as text, a setting on each line. */
export function reasonMissingField(): said.Message {
    return new said.Message('toml.reason.missing_field', 'a setting that is needed is missing');
}

/** TOML is a way to write settings as text, a setting on each line. */
export function reasonDuplicateField(): said.Message {
    return new said.Message('toml.reason.duplicate_field', 'a setting is given twice');
}

/** A type is such as text, a number or a list. */
export function reasonInvalidType(): said.Message {
    return new said.Message('toml.reason.invalid_type', 'a value is not of the type its setting takes');
}

/** TOML is a way to write settings as text, a setting on each line. */
export function reasonInvalidValue(): said.Message {
    return new said.Message('toml.reason.invalid_value', 'a value is not one its setting takes');
}

/** It is said of a list. */
export function reasonInvalidLength(): said.Message {
    return new said.Message('toml.reason.invalid_length', 'a value holds more or fewer items than its setting takes');
}

/** It is said of a setting that takes one of a few names. */
export function reasonUnknownVariant(): said.Message {
    return new said.Message('toml.reason.unknown_variant', 'a value is not one of the names its setting takes');
}

/** The column is the place of the character on its line, counted from 1. */
export function placed(line: number | bigint, column: number | bigint, fault: said.Message): said.Message {
    return new said.Message('toml.placed', `line ${line}, column ${column}: ${fault.english}`, [
        said.publicly('line', said.whole(line)),
        said.publicly('column', said.whole(column)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** The setting is named by the keys that lead to it, such as server.port. */
export function placedSetting(line: number | bigint, column: number | bigint, setting: string, fault: said.Message): said.Message {
    return new said.Message('toml.placed_setting', `line ${line}, column ${column}, setting ${setting}: ${fault.english}`, [
        said.publicly('line', said.whole(line)),
        said.publicly('column', said.whole(column)),
        said.privately('setting', said.text(setting)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** The setting is named by the keys that lead to it, such as server.port. */
export function setting(setting: string, fault: said.Message): said.Message {
    return new said.Message('toml.setting', `setting ${setting}: ${fault.english}`, [
        said.privately('setting', said.text(setting)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}
