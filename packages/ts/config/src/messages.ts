// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The file holds settings, as an application or a person writes them. */
export function kindTooLarge(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('config.kind.too_large', `the file is longer than ${limit} byte`, given);
    }
    return new said.Message('config.kind.too_large', `the file is longer than ${limit} bytes`, given);
}

/** The file holds settings, as an application or a person writes them. */
export function kindTooManyLines(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('config.kind.too_many_lines', `the file has more than ${limit} line`, given);
    }
    return new said.Message('config.kind.too_many_lines', `the file has more than ${limit} lines`, given);
}

/** The file holds settings, as an application or a person writes them, some within others. A level is one setting within another. */
export function kindTooDeep(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('config.kind.too_deep', `the file is nested more than ${limit} level deep`, given);
    }
    return new said.Message('config.kind.too_deep', `the file is nested more than ${limit} levels deep`, given);
}

/** The file holds settings, as an application or a person writes them. */
export function kindLineBreak(): said.Message {
    return new said.Message('config.kind.line_break', 'what is written into one line holds a line end');
}

/** A key is the name of a setting. A section is a group of them. */
export function kindKey(): said.Message {
    return new said.Message('config.kind.key', 'the format cannot write the key or the section');
}

/** The path names a setting in the file by the keys that lead to it. */
export function kindPath(): said.Message {
    return new said.Message('config.kind.path', 'the format cannot name the path');
}

/** The path names a setting in the file by the keys that lead to it. */
export function kindNoPath(): said.Message {
    return new said.Message('config.kind.no_path', 'the path names no value');
}

/** The path names a setting in the file by the keys that lead to it. */
export function kindMismatch(): said.Message {
    return new said.Message('config.kind.mismatch', 'the path steps into a value of another kind');
}

/** The path names a setting in the file by the keys that lead to it. */
export function kindNotScalar(): said.Message {
    return new said.Message('config.kind.not_scalar', 'the path names what is no single value');
}

/** A key is the name of a setting. A table is a group of settings. */
export function kindKeyExists(): said.Message {
    return new said.Message('config.kind.key_exists', 'the table has that key already');
}

/** A region is a part of a file the application keeps, between two lines called its marks. */
export function kindMarks(): said.Message {
    return new said.Message('config.kind.marks', 'the marks could be read as each other or as nothing');
}

/** A region is a part of a file the application keeps, between two lines called its marks. */
export function kindBody(): said.Message {
    return new said.Message('config.kind.body', "the region's body holds a line that starts as a mark");
}

/** The file holds settings, as an application or a person writes them. */
export function kindUnclosed(): said.Message {
    return new said.Message('config.kind.unclosed', 'a quote nothing closes would take the value written');
}

/** INI is a way to write settings as text. */
export function kindNested(): said.Message {
    return new said.Message('config.kind.nested', 'a list within a list has no place in an INI file');
}

/** PHP is a language, and the file one of its programs that returns settings. */
export function phpRefused(): said.Message {
    return new said.Message('config.php.refused', 'the file is not PHP as it is read here');
}

/** PHP is a language, and the file one of its programs that returns settings. */
export function phpNoArray(): said.Message {
    return new said.Message('config.php.no_array', 'the file returns no array written in it');
}

/** PHP is a language, and the file one of its programs that returns settings. An expression is code that works out a value. */
export function phpExpression(): said.Message {
    return new said.Message('config.php.expression', 'an expression is kept, and never written');
}

/** XML is a way to write settings as text, in elements within each other. A document type says what the elements of a file may be. */
export function xmlDoctype(): said.Message {
    return new said.Message('config.xml.doctype', 'a document type is not read');
}

/** XML is a way to write settings as text, in elements within each other. An entity is a name for a character, such as `&amp;`. */
export function xmlEntity(): said.Message {
    return new said.Message('config.xml.entity', 'an entity is not one of the five XML defines');
}

/** XML is a way to write settings as text, in elements within each other. */
export function xmlNoRoot(): said.Message {
    return new said.Message('config.xml.no_root', 'the file has no element');
}

/** XML is a way to write settings as text, in elements within each other. */
export function xmlMalformed(): said.Message {
    return new said.Message('config.xml.malformed', 'the file is not XML');
}

/** XML is a way to write settings as text, in elements within each other. */
export function xmlUnwritable(): said.Message {
    return new said.Message('config.xml.unwritable', 'the value holds a character XML cannot hold');
}

/** The column is the place of the character on its line, counted from 1. */
export function placed(line: number | bigint, column: number | bigint, fault: said.Message): said.Message {
    return new said.Message('config.placed', `line ${line}, column ${column}: ${fault.english}`, [
        said.publicly('line', said.whole(line)),
        said.publicly('column', said.whole(column)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** The setting is named by the keys that lead to it, such as server.port. */
export function placedSetting(line: number | bigint, column: number | bigint, setting: string, fault: said.Message): said.Message {
    return new said.Message('config.placed_setting', `line ${line}, column ${column}, setting ${setting}: ${fault.english}`, [
        said.publicly('line', said.whole(line)),
        said.publicly('column', said.whole(column)),
        said.privately('setting', said.text(setting)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}

/** The setting is named by the keys that lead to it, such as server.port. */
export function setting(setting: string, fault: said.Message): said.Message {
    return new said.Message('config.setting', `setting ${setting}: ${fault.english}`, [
        said.privately('setting', said.text(setting)),
        said.publicly('fault', said.nested(fault.said)),
    ]);
}
