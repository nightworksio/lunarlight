// What the vectors do not ask: that the bounds are the crate's, and how the text is cut into lines.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    MOST_FIELD_BYTES,
    MOST_MESSAGE_BYTES,
    MOST_PATTERN_BYTES,
    MOST_TITLE_BYTES,
    MOST_UPDATES,
    readBumps,
} from '../src/index.ts';

const GROUP = 'Bump the x group with 1 update\n\nUpdates `a` from 1 to 2\n';

test("the bounds are the crate's own", () => {
    expect(tables('version')).toEqual({
        MOST_FIELD_BYTES,
        MOST_MESSAGE_BYTES,
        MOST_PATTERN_BYTES,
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

test("a body's sentence is read in each form a bot writes it, and refused where one falls short", () => {
    const read = (line: string) =>
        readBumps(`Bump the x group with 1 update\n\n${line}\n`)?.updates.map(({ bump }) => bump);
    const a = [{ package: 'a', from: '1', to: '2' }];
    expect(read('Bumps [a](https://a.example) from 1 to 2.')).toEqual(a);
    expect(read('Bumps `a` from 1 to 2.')).toEqual(a);
    expect(read('Bumps a from 1 to 2.')).toEqual(a);
    for (const short of [
        'Bumps [a from 1 to 2.',
        'Bumps [a](https://a.example from 1 to 2.',
        'Bumps `a from 1 to 2.',
        'Bumps a',
        'Bumps a from 1 to 2',
        'Updates `a from 1 to 2',
        'Updates `a` from 1',
        'Updates `a` from one to 2',
        'Updates `a` from 1 to two',
    ]) {
        expect(read(short), short).toBeUndefined();
    }
});

test("a block's lines are read up to what is none of its, and a field it does not know is passed over", () => {
    const block = (lines: string) =>
        readBumps(`Bump the x group with 1 update\n\n---\nupdated-dependencies:\n${lines}`)
            ?.updates;
    const entry = '- dependency-name: a\n  dependency-version: 2\n';
    expect(block(entry)?.map(({ bump }) => bump.package)).toEqual(['a']);
    // A field with no colon, one of no value and one it does not know say nothing.
    const said = block(`${entry}  no colon\n  dependency-type:\n  other: x\n`);
    expect(said?.[0]?.dependencyType).toBeUndefined();
    // A field before any entry ends the block, and so does an entry of no name.
    expect(block(`  dependency-name: a\n${entry}`)).toBeUndefined();
    expect(block(`- dependency-name:\n  dependency-version: 2\n`)).toBeUndefined();
    // A `---` that ends the message opens no block.
    expect(readBumps('Bump a from 1 to 2\n\n---')?.updates).toHaveLength(1);
    // Past the most updates, the entries are left out.
    const many = Array.from({ length: MOST_UPDATES + 1 }, (_, at) => {
        return `- dependency-name: p${at}\n  dependency-version: 1\n`;
    }).join('');
    expect(block(many)).toHaveLength(MOST_UPDATES);
});

test('a subject that lists the packages is read with the ones the block names', () => {
    const block =
        '---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 2\n- dependency-name: b\n  dependency-version: 3\n';
    expect(readBumps(`Bump a and b\n\n${block}`)?.updates.map(({ bump }) => bump.package)).toEqual([
        'a',
        'b',
    ]);
    // A subject whose opening bracket is never closed is no bot's.
    expect(readBumps(`[deps Bump a and b\n\n${block}`)).toBeUndefined();
});
