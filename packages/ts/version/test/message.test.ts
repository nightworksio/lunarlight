// What the vectors do not ask: that the bounds are the crate's, and how the text is cut into lines.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    MOST_FIELD_BYTES,
    MOST_MESSAGE_BYTES,
    MOST_TITLE_BYTES,
    MOST_UPDATES,
    readBumps,
} from '../src/index.ts';

const GROUP = 'Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\n';

test("the bounds are the crate's own", () => {
    expect(tables('version')).toEqual({
        MOST_FIELD_BYTES,
        MOST_MESSAGE_BYTES,
        MOST_TITLE_BYTES,
        MOST_UPDATES,
    });
});

test('an update is its package, its versions and what the block says of it', () => {
    const bumps = readBumps(
        `${GROUP}\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\n  dependency-type: indirect\n  update-type: version-update:semver-major\n  dependency-group: x\n...\n`,
    );
    expect(bumps).toEqual({
        group: 'x',
        declared: 1,
        updates: [
            {
                bump: { package: 'a', from: '1', to: '2' },
                dependencyType: 'indirect',
                updateType: 'version-update:semver-major',
                group: 'x',
                evidence: 'both',
            },
        ],
    });
});

test('a message is held to its bytes in UTF-8, not to its characters', () => {
    const fill = (bytes: number): string => `${GROUP}${'é'.repeat(bytes / 2)}`;
    const fits = MOST_MESSAGE_BYTES - GROUP.length;
    expect(readBumps(fill(fits))?.updates).toHaveLength(1);
    expect(readBumps(fill(fits + 2))).toBeUndefined();
});

test('a name is held to its bytes in UTF-8', () => {
    const named = (name: string): string =>
        `Bump the x group with 1 update\n\nUpdates \`${name}\` from 1 to 2\n`;
    expect(readBumps(named('é'.repeat(MOST_FIELD_BYTES / 2)))).toBeDefined();
    expect(readBumps(named('é'.repeat(MOST_FIELD_BYTES / 2 + 1)))).toBeUndefined();
});

test('a line ends at a line feed, and a carriage return goes only before one', () => {
    expect(readBumps(GROUP.replaceAll('\n', '\r\n'))?.updates).toHaveLength(1);
    // A `---` that a bare `\r` follows is no block's start, as the crate's `lines` reads it.
    const block = 'updated-dependencies:\n- dependency-name: b\n  dependency-version: 3\n';
    expect(readBumps(`${GROUP}---\r\n${block}`)?.updates).toHaveLength(2);
    expect(readBumps(`${GROUP}---\r${block}`)?.updates).toHaveLength(1);
    expect(readBumps('')).toBeUndefined();
});

test('white space is the characters Rust calls so', () => {
    // U+0085 is white space to Rust and not to JavaScript, and U+FEFF the other way about.
    expect(readBumps(`${GROUP.trimEnd()}\u0085\n`)?.updates).toHaveLength(1);
    expect(readBumps(`${GROUP.trimEnd()}\uFEFF\n`)?.updates[0]?.bump.to).toBe('2\uFEFF');
});

test('a long run of white space inside a line is read once', () => {
    const run = ' '.repeat(MOST_MESSAGE_BYTES - GROUP.length - 64);
    const started = performance.now();
    expect(readBumps(`${GROUP}${run}x\n---\n${run.slice(0, 8)}x\n`)?.updates).toHaveLength(1);
    expect(performance.now() - started).toBeLessThan(1_000);
});

test('a declared count is what a u32 holds', () => {
    const declared = (count: string): number | undefined =>
        readBumps(`Bump the x group with ${count} updates\n\nUpdates \`a\` from 1 to 2\n`)
            ?.declared;
    expect(declared('4294967295')).toBe(4_294_967_295);
    expect(declared('4294967296')).toBeUndefined();
    expect(declared('+3')).toBe(3);
    expect(declared('-3')).toBeUndefined();
});
