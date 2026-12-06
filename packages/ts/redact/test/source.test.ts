import { expect, test } from 'vitest';

import * as block from '../src/block.ts';
import * as fields from '../src/fields.ts';
import * as flags from '../src/flags.ts';
import * as keys from '../src/keys.ts';
import { READINGS } from '../src/rules.ts';
import { LOOK } from '../src/scan.ts';
import { RANDOM, shapes } from '../src/shape.ts';
import { LONGEST } from '../src/stream.ts';
import * as values from '../src/values.ts';
import { number, texts } from './rust.ts';

test('the shapes that ship are those of the Rust crate', () => {
    const known: Readonly<Record<string, string>> = {
        RANDOM,
        'block::NAME': texts('block.rs', 'NAME').join(''),
        'block::PATTERN': texts('block.rs', 'PATTERN').join(''),
    };
    expect(texts('shape.rs', 'SHAPES').map((text) => known[text] ?? text)).toEqual(
        shapes.flatMap(({ name, pattern, proof }) => [name, pattern, proof ?? 'None']),
    );
});

test.each([
    ['shape.rs', 'RANDOM', RANDOM],
    ['block.rs', 'WITHIN', block.WITHIN],
    ['block.rs', 'HEADER', block.HEADER],
    ['block.rs', 'BODY', block.BODY],
    ['block.rs', 'BODY_START', block.BODY_START],
    ['fields.rs', 'NESTED', fields.NESTED],
    ['fields.rs', 'PLACE', values.PLACE],
    ['fields.rs', 'NEXT', fields.NEXT],
    ['fields.rs', 'BELOW', fields.BELOW],
    ['fields.rs', 'SOURCE_ENDS', fields.SOURCE_ENDS],
    ['fields.rs', 'SOURCE', fields.SOURCE],
])('%s has the same %s', (path, name, text) => {
    expect([text]).toEqual(texts(path, name));
});

test.each([
    ['fields.rs', 'ABOUT', values.ABOUT],
    ['fields.rs', 'ONE_WORD', fields.ONE_WORD],
    ['fields.rs', 'WORDS', fields.WORDS],
    ['fields/flags.rs', 'DATABASES', flags.DATABASES],
    ['fields/flags.rs', 'BETWEEN', flags.BETWEEN],
    ['keys.rs', 'CREDENTIALS', keys.CREDENTIALS],
    ['keys.rs', 'CREDENTIAL_ENDINGS', keys.CREDENTIAL_ENDINGS],
    ['keys.rs', 'CREDENTIAL_LAST_WORDS', keys.CREDENTIAL_LAST_WORDS],
    ['keys.rs', 'RESULTS', keys.RESULTS],
    ['keys.rs', 'UNITS', keys.UNITS],
    ['keys.rs', 'ACCOUNTS', keys.ACCOUNTS],
    ['keys.rs', 'PRIVATE_CONTENT', keys.PRIVATE_CONTENT],
    ['keys.rs', 'SETTING_WORDS', keys.SETTING_WORDS],
    ['keys.rs', 'SETTING_ENDINGS', keys.SETTING_ENDINGS],
])('%s has the same %s', (path, name, listed) => {
    expect(listed).toEqual(texts(path, name));
});

test('flags that take a login are the same in either case', () => {
    const logins = texts('fields/flags.rs', 'LOGINS').map((flag) => flag.toLowerCase());
    expect(flags.LOGINS).toEqual(Array.from(new Set(logins)));
});

test.each([
    ['scan.rs', 'LOOK', LOOK],
    ['fields.rs', 'SHORTEST_KEY', fields.SHORTEST_KEY],
    ['fields.rs', 'SHORTEST_PASSWORD', values.SHORTEST_PASSWORD],
    ['fields.rs', 'LONGEST_NAME', values.LONGEST_NAME],
    ['block.rs', 'FULL', block.FULL],
    ['block.rs', 'RUN', block.RUN],
    ['rules.rs', 'READINGS', READINGS],
    ['stream.rs', 'LONGEST', LONGEST],
])('%s has the same %s', (path, name, counted) => {
    expect(counted).toBe(number(path, name));
});
