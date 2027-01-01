// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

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

/** It is shown beside what is wrong with the file. */
export function fixToml(): said.Sentence {
    return new said.Sentence('toml.fix.toml', 'Correct the file at that place, as TOML writes it.');
}

/** It is shown beside what is wrong with the file. */
export function fixRefusedSetting(): said.Sentence {
    return new said.Sentence('toml.fix.refused_setting', 'Change the setting at that place to one this application takes.');
}

/** It is shown beside what is wrong with the file. A table is a group of settings under one name. */
export function fixDuplicateKey(): said.Sentence {
    return new said.Sentence('toml.fix.duplicate_key', 'Keep one of the two, or move one into the table it belongs in.');
}

/** It is shown beside what is wrong with the file. */
export function fixUnknownField(): said.Sentence {
    return new said.Sentence('toml.fix.unknown_field', 'Take the setting out, or correct its name.');
}

/** It is shown beside what is wrong with the file. A table is a group of settings under one name. */
export function fixMissingField(): said.Sentence {
    return new said.Sentence('toml.fix.missing_field', 'Add the setting to the table it belongs in.');
}

/** It is shown beside what is wrong with the file. */
export function fixDuplicateField(): said.Sentence {
    return new said.Sentence('toml.fix.duplicate_field', 'Keep one of the two.');
}

/** It is shown beside what is wrong with the file. */
export function fixInvalidType(): said.Sentence {
    return new said.Sentence('toml.fix.invalid_type', 'Write the value as the type the setting takes, such as text in quotes.');
}

/** It is shown beside what is wrong with the file. */
export function fixInvalidValue(): said.Sentence {
    return new said.Sentence('toml.fix.invalid_value', 'Write a value the setting takes.');
}

/** It is shown beside what is wrong with the file. */
export function fixInvalidLength(): said.Sentence {
    return new said.Sentence('toml.fix.invalid_length', 'Give the setting as many items as it takes.');
}

/** It is shown beside what is wrong with the file. */
export function fixUnknownVariant(): said.Sentence {
    return new said.Sentence('toml.fix.unknown_variant', 'Write one of the names the setting takes.');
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
