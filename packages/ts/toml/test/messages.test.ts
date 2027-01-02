// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.kindTooManyLines(1),
        'the file has more than 1 line',
        'toml.kind.too_many_lines',
        { most: 1 },
    ],
    [
        messages.kindTooManyLines(2),
        'the file has more than 2 lines',
        'toml.kind.too_many_lines',
        { most: 2 },
    ],
    [
        messages.kindTooDeep(80),
        'lists and tables are nested deeper than 80',
        'toml.kind.too_deep',
        { most: 80 },
    ],
    [messages.kindNoPath(), 'the path names no value', 'toml.kind.no_path', {}],
    [
        messages.kindMismatch(),
        'the path steps into a value of another kind',
        'toml.kind.mismatch',
        {},
    ],
    [messages.kindKeyExists(), 'the table has that key already', 'toml.kind.key_exists', {}],
    [
        messages.kindNoSource(),
        'the path in the file to take from names no value',
        'toml.kind.no_source',
        {},
    ],
    [
        messages.kindSourceMismatch(),
        'the path in the file to take from steps into a value of another kind',
        'toml.kind.source_mismatch',
        {},
    ],
    [messages.reasonToml(), 'the TOML reader refuses the file', 'toml.reason.toml', {}],
    [
        messages.reasonRefusedSetting(),
        'the program refuses the setting',
        'toml.reason.refused_setting',
        {},
    ],
    [messages.reasonDuplicateKey(), 'a key is written twice', 'toml.reason.duplicate_key', {}],
    [
        messages.reasonUnknownField(),
        'a setting is not one that is read',
        'toml.reason.unknown_field',
        {},
    ],
    [
        messages.reasonMissingField(),
        'a setting that is needed is missing',
        'toml.reason.missing_field',
        {},
    ],
    [
        messages.reasonDuplicateField(),
        'a setting is given twice',
        'toml.reason.duplicate_field',
        {},
    ],
    [
        messages.reasonInvalidType(),
        'a value is not of the type its setting takes',
        'toml.reason.invalid_type',
        {},
    ],
    [
        messages.reasonInvalidValue(),
        'a value is not one its setting takes',
        'toml.reason.invalid_value',
        {},
    ],
    [
        messages.reasonInvalidLength(),
        'a value holds more or fewer items than its setting takes',
        'toml.reason.invalid_length',
        {},
    ],
    [
        messages.reasonUnknownVariant(),
        'a value is not one of the names its setting takes',
        'toml.reason.unknown_variant',
        {},
    ],
    [
        messages.placedSetting(2, 3, 's1', within),
        'line 2, column 3, setting s1: within',
        'toml.placed_setting',
        { line: 2, column: 3, setting: null, fault: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.setting('s1', within),
        'setting s1: within',
        'toml.setting',
        { setting: null, fault: { id: 'acme.within', arguments: {} } },
    ],
    [messages.fixToml(), 'Correct the file at that place, as TOML writes it.', 'toml.fix.toml', {}],
    [
        messages.fixRefusedSetting(),
        'Change the setting at that place to one this application takes.',
        'toml.fix.refused_setting',
        {},
    ],
    [
        messages.fixDuplicateKey(),
        'Keep one of the two, or move one into the table it belongs in.',
        'toml.fix.duplicate_key',
        {},
    ],
    [
        messages.fixUnknownField(),
        'Take the setting out, or correct its name.',
        'toml.fix.unknown_field',
        {},
    ],
    [
        messages.fixMissingField(),
        'Add the setting to the table it belongs in.',
        'toml.fix.missing_field',
        {},
    ],
    [messages.fixDuplicateField(), 'Keep one of the two.', 'toml.fix.duplicate_field', {}],
    [
        messages.fixInvalidType(),
        'Write the value as the type the setting takes, such as text in quotes.',
        'toml.fix.invalid_type',
        {},
    ],
    [messages.fixInvalidValue(), 'Write a value the setting takes.', 'toml.fix.invalid_value', {}],
    [
        messages.fixInvalidLength(),
        'Give the setting as many items as it takes.',
        'toml.fix.invalid_length',
        {},
    ],
    [
        messages.fixUnknownVariant(),
        'Write one of the names the setting takes.',
        'toml.fix.unknown_variant',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
