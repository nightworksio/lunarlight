// The limits a caller is given where it sets none are the Rust crate's, as the crate's own test
// writes them into its tables, so the two cannot drift.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { Limits, XML_MOST_DEPTH } from '../src/index.ts';

test('the default limits are the Rust crate’s', () => {
    const limits = new Limits();
    expect(tables('config')['LIMITS']).toEqual({
        bytes: limits.mostBytes(),
        lines: limits.mostLines(),
    });
});

test('an XML file’s elements nest as deep as the Rust crate lets them', () => {
    expect(tables('config')['XML']).toEqual({ depth: XML_MOST_DEPTH });
});
