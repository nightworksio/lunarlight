// Every pattern and every list of words is the Rust crate's, as the crate's own test writes them
// into its tables, so the two cannot drift.
import { CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { ENTRY } from '../src/beyond.ts';
import * as block from '../src/block.ts';
import { DRAWN, DRAWN_BYTES, SHORTEST_MARKER_KEY } from '../src/drawn.ts';
import * as fields from '../src/fields.ts';
import * as flags from '../src/flags.ts';
import * as keys from '../src/keys.ts';
import { Learned } from '../src/learned.ts';
import { SHORTEST_MARKER } from '../src/marker.ts';
import { MOST_SHOWN_NAME, SHOWN_NAME_SIGNS } from '../src/named.ts';
import { DELIMITERS, KNOWN_TAG } from '../src/opener.ts';
import * as reference from '../src/reference.ts';
import { MOST_HELD_BYTES, MOST_READINGS } from '../src/rules.ts';
import { MOST_LOOK, PREFIXES } from '../src/scan.ts';
import * as spared from '../src/spared.ts';
import { ESCAPED, RANDOM, SEGMENT, SLASH, shapes } from '../src/shape.ts';
import { LONGEST_LINE } from '../src/stream.ts';
import * as values from '../src/values.ts';
import { tables } from '../../tools/files.ts';
import { rust } from './rust.ts';

test('the shapes that ship are those of the Rust crate', () => {
    expect(rust['SHAPES']).toEqual(
        shapes.map(({ name, pattern, proof, checksum }) => [
            name,
            pattern,
            proof ?? null,
            checksum ?? null,
        ]),
    );
});

test('the JWT shape is the one rule the Rust crate of secrets writes', () => {
    expect(shapes.filter(({ name }) => name === 'jwt')).toEqual([
        { name: 'jwt', pattern: tables('secret')['JWT'] },
    ]);
});

test.each([
    ['NAME', block.PRIVATE_KEY.name],
    ['PATTERN', block.PRIVATE_KEY.pattern],
    ['RANDOM', RANDOM],
    ['SLASH', SLASH],
    ['SEGMENT', SEGMENT],
    ['ESCAPED', ESCAPED],
    ['WITHIN', block.WITHIN],
    ['HEADER', block.HEADER],
    ['BODY', block.BODY],
    ['BODY_START', block.BODY_START],
    ['NESTED', fields.NESTED],
    ['PLACE', values.PLACE],
    ['NEXT', fields.NEXT],
    ['BELOW', fields.BELOW],
    ['ENTRY', ENTRY],
    ['KNOWN_TAG', KNOWN_TAG],
    ['DELIMITERS', DELIMITERS],
    ['PREFIXES', PREFIXES],
    ['NUMBER', fields.NUMBER],
    ['LITERALS', fields.LITERALS],
    ['SOURCE_ENDS', fields.SOURCE_ENDS],
    ['SOURCE', fields.SOURCE],
    ['ABOUT', values.ABOUT],
    ['ONE_WORD', fields.ONE_WORD],
    ['WORDS', fields.WORDS],
    ['DATABASES', flags.DATABASES],
    ['BETWEEN', flags.BETWEEN],
    ['LOGIN_COMMANDS', flags.LOGIN_COMMANDS],
    ['PROSE', flags.PROSE],
    ['ESCAPED_EQUALS', fields.ESCAPED_EQUALS],
    ['ESCAPED_AMPERSAND', fields.ESCAPED_AMPERSAND],
    ['CREDENTIALS', keys.CREDENTIALS],
    ['CREDENTIAL_ENDINGS', CREDENTIAL_ENDINGS],
    ['CREDENTIAL_LAST_WORDS', CREDENTIAL_LAST_WORDS],
    ['RESULTS', keys.RESULTS],
    ['UNITS', keys.UNITS],
    ['ACCOUNTS', keys.ACCOUNTS],
    ['PRIVATE_CONTENT', keys.PRIVATE_CONTENT],
    ['MOST_LOOK', MOST_LOOK],
    ['SHORTEST_KEY', fields.SHORTEST_KEY],
    ['SHORTEST_PASSWORD', values.SHORTEST_PASSWORD],
    ['MOST_KEY_BYTES', values.MOST_KEY_BYTES],
    ['FULL', block.FULL],
    ['MOST_RUN', block.MOST_RUN],
    ['MOST_READINGS', MOST_READINGS],
    ['MOST_SHOWN_NAME', MOST_SHOWN_NAME],
    ['SHOWN_NAME_SIGNS', SHOWN_NAME_SIGNS],
    ['LONGEST_LINE', LONGEST_LINE],
    ['DRAWN', DRAWN],
    ['DRAWN_BYTES', DRAWN_BYTES],
    ['SHORTEST_MARKER_KEY', SHORTEST_MARKER_KEY],
    ['SHORTEST_MARKER', SHORTEST_MARKER],
    ['MOST_HELD_BYTES', MOST_HELD_BYTES],
    ['MOST_EDGE_BYTES', block.MOST_EDGE_BYTES],
    ['MARGIN_SECONDS', Learned.MARGIN],
    ['RETAINED_SECONDS', Learned.RETAINED],
    ['MANY_VALUES', Learned.MANY_VALUES],
    ['MOST_BYTES', reference.MOST_BYTES],
    ['MOST_WORD_BYTES', reference.MOST_WORD_BYTES],
    ['GLUED', spared.GLUED],
    ['GLUED_AFTER', spared.GLUED_AFTER],
])('the Rust crate has the same %s', (name, value) => {
    expect(value).toEqual(rust[name]);
});

test('flags that take a login are the same in either case', () => {
    const logins = (rust['LOGINS'] as string[]).map((flag) => flag.toLowerCase());
    expect(flags.LOGINS).toEqual(Array.from(new Set(logins)));
});
