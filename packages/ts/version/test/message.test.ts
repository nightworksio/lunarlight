// What the vectors do not ask: that the bounds are the crate's, and how the text is cut into lines.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    MOST_FIELD_BYTES,
    MOST_MESSAGE_BYTES,
    MOST_PATTERN_BYTES,
    MOST_TITLE_BYTES,
    MOST_UPDATES,
    bumpsComplete,
    readBumps,
    semverStep,
    type Bump,
    type Bumps,
    type Update,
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
        leftOut: 0,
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

test('a declared count is held to what a u32 holds', () => {
    const declared = (count: string): number | undefined =>
        readBumps(`Bump the x group with ${count} updates\n\nUpdates \`a\` from 1 to 2\n`)
            ?.declared;
    expect(declared('4294967295')).toBe(4_294_967_295);
    expect(declared('4294967296')).toBe(4_294_967_295);
    expect(declared('9'.repeat(400))).toBe(4_294_967_295);
    expect(declared('0')).toBe(0);
    expect(declared('+')).toBeUndefined();
    expect(declared('+3')).toBe(3);
    expect(declared('-3')).toBeUndefined();
    expect(declared('1e3')).toBeUndefined();
    expect(declared('0x10')).toBeUndefined();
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
    ]) {
        expect(read(short), short).toBeUndefined();
    }
    // A sentence in its form whose versions do not read keeps its package, with none.
    const unread = [{ package: 'a', from: undefined, to: undefined }];
    for (const short of [
        'Updates `a` from 1',
        'Updates `a` from one to 2',
        'Updates `a` from 1 to two',
        'Bumps a from 1.',
    ]) {
        expect(read(short), short).toEqual(unread);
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
    // A name before every entry is counted, and an entry of no name is left out.
    expect(block(`  dependency-name: b\n${entry}`)?.map(({ bump }) => bump.package)).toEqual(['a']);
    expect(block(`- dependency-name:\n  dependency-version: 2\n`)).toBeUndefined();
    // A `---` that ends the message opens no block.
    expect(readBumps('Bump a from 1 to 2\n\n---')?.updates).toHaveLength(1);
    // Past the most updates, the entries are left out.
    const many = Array.from({ length: MOST_UPDATES + 1 }, (_, at) => {
        return `- dependency-name: p${at}\n  dependency-version: 1\n`;
    }).join('');
    expect(block(many)).toHaveLength(MOST_UPDATES);
    const bumps = readBumps(
        `Bump the x group with 1 update\n\n---\nupdated-dependencies:\n${many}`,
    );
    expect(bumps?.leftOut).toBe(1);
    expect(bumps === undefined ? undefined : bumpsComplete(bumps)).toBe(false);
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

/** The updates of a group's message whose body is `body`. */
function grouped(body: string): readonly Update[] | undefined {
    return readBumps(`Bump the x group with 1 update\n\n${body}\n`)?.updates;
}

/** The bumps of a group's message whose body is `body`. */
function bumped(body: string): readonly Bump[] | undefined {
    return grouped(body)?.map(({ bump }) => bump);
}

/** A block of the entries `entries`, each a name and a version. */
function blocked(...entries: readonly (readonly [string, string])[]): string {
    const listed = entries.map(
        ([name, version]) => `- dependency-name: ${name}\n  dependency-version: ${version}\n`,
    );
    return `---\nupdated-dependencies:\n${listed.join('')}`;
}

test("a sentence's versions are read with no space inside, and what follows its name in two fields' bytes", () => {
    expect(bumped('Updates `a` from   1   to   2')).toEqual([{ package: 'a', from: '1', to: '2' }]);
    const unread = [{ package: 'a', from: undefined, to: undefined }];
    expect(bumped('Updates `a` from 1 2 to 3')).toEqual(unread);
    expect(bumped('Updates `a` from 1 to 2 3')).toEqual(unread);
    expect(bumped('Updates `a` from 1.2.3')).toEqual(unread);
    expect(bumped('Updates `a` at 2')).toEqual(unread);
    const to = (bytes: number): string => `2${'x'.repeat(bytes - ' from 1 to 2'.length)}`;
    expect(bumped(`Updates \`a\` from 1 to ${to(MOST_FIELD_BYTES * 2)}`)?.[0]?.to).toBe(
        to(MOST_FIELD_BYTES * 2),
    );
    expect(bumped(`Updates \`a\` from 1 to ${to(MOST_FIELD_BYTES * 2 + 1)}`)).toEqual(unread);
});

test("a `Bumps` sentence is a bot's only where it opens so, names no group and ends in a stop", () => {
    expect(bumped('Bumps [a)](https://a.example) from 1 to 2.')?.[0]?.package).toBe('a)');
    expect(bumped('Bumps a from 1 to 2x')).toBeUndefined();
    expect(bumped('Bumps a.')).toBeUndefined();
    expect(bumped('Hello a from 1 to 2.')).toBeUndefined();
    expect(bumped('Bumps the from 1 to 2.')).toBeUndefined();
});

test('the same bump is kept once, and one that differs in either version is another', () => {
    const lines = [
        'Updates `a` from 1 to 2',
        'Updates `a` from 0 to 2',
        'Updates `a` from 1 to 3',
        'Updates `a` from 1 to 2',
    ];
    expect(bumped(lines.join('\n'))).toHaveLength(3);
});

test("a block's version with a space in it is none, and its entry is kept", () => {
    const updates = grouped(`Updates \`a\` from 1 to 2\n${blocked(['a', '2 3'], ['b', '1 2'])}`);
    expect(updates?.map(({ evidence }) => evidence)).toEqual(['text', 'metadata']);
    expect(updates?.[1]?.bump).toEqual({ package: 'b', from: undefined, to: undefined });
});

/** What `message` reads as, or a failure of the test where it is no bot's. */
function bumpsOf(message: string): Bumps {
    const bumps = readBumps(message);
    if (bumps === undefined) {
        throw new TypeError(`no bot's message: ${message}`);
    }
    return bumps;
}

test('every way an entry names no package is left out and counted', () => {
    const text = 'Updates `a` from 1 to 2\n';
    for (const entry of [
        '- dependency-version: 3\n',
        "- dependency-name: ''\n",
        '- dependency-name: b c\n',
        '- dependency-name: b,c\n',
        `- dependency-name: ${'n'.repeat(MOST_FIELD_BYTES + 1)}\n`,
    ]) {
        const bumps = bumpsOf(
            `Bump the x group with 2 updates\n\n${text}${blocked(['a', '2'])}${entry}`,
        );
        expect(bumps.updates, entry).toHaveLength(1);
        expect(bumps.leftOut, entry).toBe(1);
        expect(bumpsComplete(bumps), entry).toBe(false);
    }
});

test('a sentence past the most updates is counted, and one that repeats a kept one is not', () => {
    const lines = Array.from(
        { length: MOST_UPDATES + 2 },
        (_, at) => `Updates \`p${at}\` from 1 to 2`,
    );
    const message = `Bump the x group with ${MOST_UPDATES} updates\n\n${lines.join('\n')}\nUpdates \`p0\` from 1 to 2\n`;
    expect(bumpsOf(message).leftOut).toBe(2);
});

test('an entry past the room the text leaves is counted', () => {
    const names = Array.from({ length: MOST_UPDATES }, (_, at): [string, string] => [
        `e${at}`,
        '2',
    ]);
    const bumps = bumpsOf(
        `Bump the x group with 1 update\n\nUpdates \`t\` from 1 to 2\n${blocked(...names)}`,
    );
    expect(bumps.leftOut).toBe(1);
    expect(bumps.updates.at(-1)?.bump.package).toBe(`e${MOST_UPDATES - 2}`);
});

test("every block of a message is read, and a field before a later block's first entry is none", () => {
    const bumps = bumpsOf(
        `Bump the x group with 2 updates\n\n${blocked(['a', '2'])}...\n${blocked(['b', '3'])}...\n---\nupdated-dependencies:\n  dependency-version: 9\n`,
    );
    expect(bumps.updates.map(({ bump }) => [bump.package, bump.to])).toEqual([
        ['a', '2'],
        ['b', '3'],
    ]);
    expect(bumpsComplete(bumps)).toBe(true);
});

test('a group is complete where it declares no more than it keeps and leaves nothing out', () => {
    const complete = (count: string): boolean =>
        bumpsComplete(bumpsOf(`Bump the x group${count}\n\nUpdates \`a\` from 1 to 2\n`));
    expect(complete(' with 2 updates')).toBe(false);
    expect(complete(' with 1 update')).toBe(true);
    expect(complete(' with 0 updates')).toBe(true);
    expect(complete('')).toBe(true);
});

test('an update-type names its step only as Dependabot writes it', () => {
    const step = (kind: string) =>
        bumpsOf(`Bump the x group with 1 update\n\n${blocked(['a', '2'])}${kind}`).updates.map(
            (update) => semverStep(update),
        )[0];
    expect(step('  update-type: version-update:semver-major\n')).toBe('major');
    expect(step('  update-type: version-update:semver-minor\n')).toBe('minor');
    expect(step("  update-type: 'version-update:semver-patch'\n")).toBe('patch');
    expect(step('  update-type: version-update:semver-Patch\n')).toBeUndefined();
    expect(step('  update-type: semver-major\n')).toBeUndefined();
    expect(step('')).toBeUndefined();
});

test('the text and the block together keep the most updates', () => {
    const names = Array.from({ length: MOST_UPDATES }, (_, at): [string, string] => [
        `e${at}`,
        '2',
    ]);
    expect(grouped(`Updates \`t\` from 1 to 2\n${blocked(...names)}`)).toHaveLength(MOST_UPDATES);
});

test('an entry past the most of a block is none the text can be told by', () => {
    const names = Array.from({ length: MOST_UPDATES + 1 }, (_, at): [string, string] => [
        `e${at}`,
        '2',
    ]);
    const updates = grouped(`Updates \`e${MOST_UPDATES}\` from 1 to 2\n${blocked(...names)}`);
    expect(updates?.[0]?.evidence).toBe('text');
});

test('a block opens with a `---` line and its `updated-dependencies:` line, and no other two', () => {
    const entry = blocked(['b', '3']).split('\n').slice(2).join('\n');
    const text = 'Updates `a` from 1 to 2';
    expect(grouped(`${text}\n---\nupdated-dependencies:\n${entry}`)).toHaveLength(2);
    expect(grouped(`${text}\nnot a rule\nupdated-dependencies:\n${entry}`)).toHaveLength(1);
    expect(grouped(`${text}\n---\nnot the block\n${entry}`)).toHaveLength(1);
});

test("a block's line with no colon, and an entry with no name, say nothing", () => {
    const text = 'Updates `a` from 1 to 2';
    expect(
        grouped(`${text}\n---\nupdated-dependencies:\n- dependency-namea\n  dependency-version: 3`),
    ).toHaveLength(1);
    expect(grouped(`${text}\n---\nupdated-dependencies:\n- dependency-version: 3`)).toHaveLength(1);
});

test("a block's value is taken out of the quotes around it, and only of both", () => {
    const typed = (value: string): string | undefined =>
        grouped(
            `Updates \`a\` from 1 to 2\n${blocked(['a', '2'])}  dependency-type: ${value}\n`,
        )?.[0]?.dependencyType;
    expect(typed('"x"')).toBe('x');
    expect(typed("'x'")).toBe('x');
    expect(typed('""')).toBeUndefined();
    expect(typed('"')).toBe('"');
    expect(typed('x"')).toBe('x"');
    expect(typed('"x')).toBe('"x');
    expect(typed('xy')).toBe('xy');
});

test("a subject is a group's or a list of every package the body names, in its words", () => {
    const text = 'Updates `a` from 1 to 2\nUpdates `b` from 1 to 2\n';
    expect(readBumps(` Bump\tthe x group with 1 update\n\n${text}`)?.group).toBe('x');
    expect(readBumps(`Update the x group with 1 update\n\n${text}`)?.group).toBe('x');
    expect(readBumps(`Bump a\n\nUpdates \`a\` from 1 to 2\n`)).toBeUndefined();
    expect(readBumps(`Bump a and b in /\n\n${text}`)?.updates).toHaveLength(2);
    expect(readBumps(`Bump a and b\n\n${text}Updates \`c\` from 1 to 2\n`)).toBeUndefined();
});

test('a sentence that does not read keeps its package where nothing else says it, or is counted', () => {
    const text = 'Updates `a` from 1 to 2\n';
    const read = (line: string): Bumps =>
        bumpsOf(`Bump the x group with 2 updates\n\n${text}${line}\n`);
    // Its name is one: the package is kept once, with no version.
    for (const line of ['Updates `b` from x to y', 'Updates `b` 1 to 2\nUpdates `b` 1 to 2']) {
        const bumps = read(line);
        expect(bumps.updates.map(({ bump }) => bump)).toEqual([
            { package: 'a', from: '1', to: '2' },
            { package: 'b', from: undefined, to: undefined },
        ]);
        expect(bumps.updates[1]?.evidence).toBe('text');
        expect(bumpsComplete(bumps)).toBe(true);
    }
    // It is kept beside a sentence that reads, the block or the title that names its package.
    expect(read('Updates `a` from x to y').updates.map(({ bump }) => bump.to)).toEqual([
        '2',
        undefined,
    ]);
    expect(
        read(`Updates \`b\` from x to y\n${blocked(['b', '3'])}`).updates.map(
            ({ bump }) => bump.to,
        ),
    ).toEqual(['2', '3', undefined]);
    expect(bumpsOf('Bump a from 1 to 2\n\nBumps a from 1 to next.\n').updates).toHaveLength(2);
    // Its name is none: each line is counted.
    for (const line of [
        'Updates `` from 1 to 2',
        'Updates `b c` from 1 to 2',
        'Bumps [b,c](https://x) from 1 to 2.',
        `Updates \`${'n'.repeat(MOST_FIELD_BYTES + 1)}\` from 1 to 2`,
    ]) {
        const bumps = read(line);
        expect(bumps.updates, line).toHaveLength(1);
        expect(bumps.leftOut, line).toBe(1);
    }
    expect(read('Updates `b c` from 1 to 2\nUpdates `b c` from 1 to 2').leftOut).toBe(2);
});

test('sentences that do not read are held to the most updates', () => {
    const lines = Array.from(
        { length: MOST_UPDATES + 3 },
        (_, at) => `Updates \`u${at}\` from x to y`,
    ).join('\n');
    const alone = bumpsOf(`Bump the x group\n\n${lines}\n`);
    expect(alone.updates).toHaveLength(MOST_UPDATES);
    expect(alone.leftOut).toBe(3);
    const after = bumpsOf(`Bump the x group\n\nUpdates \`t\` from 1 to 2\n${lines}\n`);
    expect(after.leftOut).toBe(4);
    expect(after.updates.at(-1)?.bump.package).toBe(`u${MOST_UPDATES - 2}`);
});

test("a title the text does not say is an update of its own, after the text's", () => {
    const title = 'Bump a from 1.0.0 to 2.0.0\n\n';
    const moves = (body: string) =>
        bumpsOf(`${title}${body}`).updates.map(({ bump }) => [bump.package, bump.from, bump.to]);
    expect(moves('Bumps [b](https://x) from 1.0.0 to 1.0.1.\n')).toEqual([
        ['b', '1.0.0', '1.0.1'],
        ['a', '1.0.0', '2.0.0'],
    ]);
    expect(moves('Bumps [a](https://x) from 1.0.0 to 1.0.1.\n')).toEqual([
        ['a', '1.0.0', '1.0.1'],
        ['a', '1.0.0', '2.0.0'],
    ]);
    expect(moves('Bumps [a](https://x) from 0.9.0 to 2.0.0.\n')).toHaveLength(2);
    expect(moves('Bumps [a](https://x) from 1.0.0 to 2.0.0.\n')).toHaveLength(1);
    expect(moves('Updates `a` to 2.0.0\n')).toEqual([['a', undefined, '2.0.0']]);
    expect(
        bumpsOf('Update dependency a to v2.0.0\n\nBumps a from 1.0.0 to 2.0.0.\n').updates,
    ).toHaveLength(1);
    const many = Array.from({ length: MOST_UPDATES }, (_, at) => `Updates \`p${at}\` from 1 to 2`);
    expect(bumpsOf(`${title}${many.join('\n')}\n`).leftOut).toBe(1);
});

test('a block ends at the first line that is none of its, which is read as text', () => {
    const head = 'Bump the x group with 2 updates\n\n';
    const entry = blocked(['a', '2']);
    const packages = (message: string) => bumpsOf(message).updates.map(({ bump }) => bump.package);
    expect(packages(`${head}${entry}Bumps [b](https://x) from 1.0.0 to 2.0.0.\n`)).toEqual([
        'b',
        'a',
    ]);
    expect(packages(`${head}${entry}${blocked(['b', '3'])}`)).toEqual(['a', 'b']);
    expect(packages(`${head}${entry}...  \nUpdates \`b\` from 1 to 2\n`)).toEqual(['b', 'a']);
});

test('an indented list is read as entries, and a second name in one entry is counted', () => {
    const head = 'Bump the x group with 2 updates\n\n---\nupdated-dependencies:\n';
    const indented = bumpsOf(
        `${head}  - dependency-name: a\n    dependency-version: 2.0.0\n    update-type: version-update:semver-major\n  - dependency-name: b\n    dependency-version: 3\n...\n`,
    );
    expect(indented.updates.map(({ bump }) => [bump.package, bump.to])).toEqual([
        ['a', '2.0.0'],
        ['b', '3'],
    ]);
    expect(indented.updates.map((update) => semverStep(update))).toEqual(['major', undefined]);
    expect(bumpsComplete(indented)).toBe(true);
    const long = 'n'.repeat(MOST_FIELD_BYTES + 1);
    for (const second of ['b', long]) {
        const bumps = bumpsOf(
            `${head}- dependency-name: a\n  dependency-name: ${second}\n  dependency-version: 2\n`,
        );
        expect(bumps.updates.map(({ bump }) => bump.package)).toEqual(['a']);
        expect(bumps.leftOut).toBe(1);
    }
    expect(
        bumpsOf(`${head}  dependency-version: 9\n- dependency-name: a\n  dependency-version: 2\n`)
            .leftOut,
    ).toBe(0);
});

test("a group's count is held to the packages kept, each name once", () => {
    const entries = blocked(['a', '2'], ['a', '2']);
    expect(bumpsComplete(bumpsOf(`Bump the x group with 2 updates\n\n${entries}`))).toBe(false);
    expect(bumpsComplete(bumpsOf(`Bump the x group with 1 update\n\n${entries}`))).toBe(true);
});

test('a name after a block that ends early is counted', () => {
    const head =
        'Bump a from 1.0.0 to 1.0.1\n\nBumps [a](https://x) from 1.0.0 to 1.0.1.\n\n---\nupdated-dependencies:\n- dependency-name: a\n  dependency-version: 1.0.1\n';
    for (const tail of [
        '\n- dependency-name: b\n  update-type: version-update:semver-major\n...\n',
        '-\n  dependency-name: b\n...\n',
        '# a comment\n- dependency-name: b\n...\n',
        '\t- dependency-name: b\n...\n',
        '  -\tdependency-name: b\n',
        '\n"dependency-name" : b\n',
        '\nDependency-Name: b\n',
    ]) {
        const bumps = bumpsOf(`${head}${tail}`);
        expect(
            bumps.updates.map(({ bump }) => bump.package),
            tail,
        ).toEqual(['a']);
        expect(bumps.leftOut, tail).toBe(1);
        expect(bumpsComplete(bumps), tail).toBe(false);
    }
    for (const tail of ['\nThe dependency-name field.\n', '\ndependency-names: b\n']) {
        expect(bumpsComplete(bumpsOf(`${head}${tail}`)), tail).toBe(true);
    }
});

test('a block opens at a `---` with white space after it', () => {
    const bumps = bumpsOf(
        'Bump a from 1.0.0 to 1.0.1\n\nBumps [a](https://x) from 1.0.0 to 1.0.1.\n\n---  \nupdated-dependencies:\n- dependency-name: b\n  dependency-version: 2.0.0\n',
    );
    expect(bumps.updates.map(({ bump }) => bump.package)).toEqual(['a', 'b']);
});

test("spellings of one name count once against a group's count", () => {
    for (const [text, entry] of [
        ['Serde', 'serde'],
        ['Foo_Bar', 'foo-bar'],
        ['foo..bar', 'FOO-bar'],
    ] as const) {
        const bumps = bumpsOf(
            `Bump the x group with 2 updates\n\nUpdates \`${text}\` from 1 to 2\n${blocked([entry, '3'])}`,
        );
        expect(bumps.updates, text).toHaveLength(2);
        expect(bumpsComplete(bumps), text).toBe(false);
    }
});

test("a name's key is read quoted, spaced or in another case", () => {
    for (const key of ['"dependency-name"', "'dependency-name' ", 'Dependency-Name']) {
        const bumps = bumpsOf(
            `Bump the x group with 1 update\n\n---\nupdated-dependencies:\n- ${key}: a\n  dependency-version: 2\n`,
        );
        expect(
            bumps.updates.map(({ bump }) => bump.package),
            key,
        ).toEqual(['a']);
    }
});
