// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.kindTooLarge(1),
        'the file is longer than 1 byte',
        'config.kind.too_large',
        { limit: 1 },
    ],
    [
        messages.kindTooLarge(2),
        'the file is longer than 2 bytes',
        'config.kind.too_large',
        { limit: 2 },
    ],
    [
        messages.kindTooManyLines(1),
        'the file has more than 1 line',
        'config.kind.too_many_lines',
        { limit: 1 },
    ],
    [
        messages.kindTooManyLines(2),
        'the file has more than 2 lines',
        'config.kind.too_many_lines',
        { limit: 2 },
    ],
    [
        messages.kindTooDeep(1),
        'the file is nested more than 1 level deep',
        'config.kind.too_deep',
        { limit: 1 },
    ],
    [
        messages.kindTooDeep(2),
        'the file is nested more than 2 levels deep',
        'config.kind.too_deep',
        { limit: 2 },
    ],
    [
        messages.kindLineBreak(),
        'what is written into one line holds a line end',
        'config.kind.line_break',
        {},
    ],
    [messages.kindKey(), 'the format cannot write the key or the section', 'config.kind.key', {}],
    [messages.kindPath(), 'the format cannot name the path', 'config.kind.path', {}],
    [messages.kindNoPath(), 'the path names no value', 'config.kind.no_path', {}],
    [
        messages.kindMismatch(),
        'the path steps into a value of another kind',
        'config.kind.mismatch',
        {},
    ],
    [
        messages.kindNotScalar(),
        'the path names what is no single value',
        'config.kind.not_scalar',
        {},
    ],
    [messages.kindKeyExists(), 'the table has that key already', 'config.kind.key_exists', {}],
    [
        messages.kindMarks(),
        'the marks could be read as each other or as nothing',
        'config.kind.marks',
        {},
    ],
    [
        messages.kindBody(),
        "the region's body holds a line that starts as a mark",
        'config.kind.body',
        {},
    ],
    [
        messages.kindUnclosed(),
        'a quote nothing closes would take the value written',
        'config.kind.unclosed',
        {},
    ],
    [
        messages.kindNested(),
        'a list within a list has no place in an INI file',
        'config.kind.nested',
        {},
    ],
    [messages.phpRefused(), 'the file is not PHP as it is read here', 'config.php.refused', {}],
    [messages.phpNoArray(), 'the file returns no array written in it', 'config.php.no_array', {}],
    [
        messages.phpExpression(),
        'an expression is kept, and never written',
        'config.php.expression',
        {},
    ],
    [messages.xmlDoctype(), 'a document type is not read', 'config.xml.doctype', {}],
    [messages.xmlEntity(), 'an entity is not one of the five XML defines', 'config.xml.entity', {}],
    [messages.xmlNoRoot(), 'the file has no element', 'config.xml.no_root', {}],
    [messages.xmlMalformed(), 'the file is not XML', 'config.xml.malformed', {}],
    [
        messages.xmlUnwritable(),
        'the value holds a character XML cannot hold',
        'config.xml.unwritable',
        {},
    ],
    [
        messages.placed(2, 3, within),
        'line 2, column 3: within',
        'config.placed',
        { line: 2, column: 3, fault: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.placedSetting(2, 3, 's1', within),
        'line 2, column 3, setting s1: within',
        'config.placed_setting',
        { line: 2, column: 3, setting: null, fault: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.setting('s1', within),
        'setting s1: within',
        'config.setting',
        { setting: null, fault: { id: 'acme.within', arguments: {} } },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
