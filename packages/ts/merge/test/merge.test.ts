import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';

import {
    CONFLICTS,
    EQUAL,
    type Hunk,
    type Judge,
    KINDS,
    Limits,
    MARKER_BASE,
    MARKER_END,
    MARKER_OURS,
    MARKER_THEIRS,
    MARKERS,
    MOST_EDITS,
    MOST_LINES,
    MergeError,
    SIDES,
    TextMerge,
    VERSIONS,
    merge,
    mergeText,
    says,
} from '../src/index.ts';
import { DIGEST, DIGEST_CUT } from './answer.ts';

/** What `merged` refuses, as its kind, the text it is about and the limit. */
function refused(merged: () => unknown): unknown {
    try {
        merged();
    } catch (error) {
        if (error instanceof MergeError) {
            return [error.kind, error.version, error.most];
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

/** The settled part that says `text`. */
function clean(text: string): Hunk {
    return { kind: 'clean', text };
}

/** The part where the base has `base`, ours `ours` and theirs `theirs`. */
function conflict(base: string, ours: string, theirs: string): Hunk {
    return { kind: 'conflict', base, ours, theirs };
}

/** The map an object's own members are. */
function map<V>(object: Readonly<Record<string, V>>): Map<string, V> {
    return new Map(Object.entries(object));
}

test("the bounds, markers, names and kinds are the crate's own", () => {
    expect(tables('merge')).toEqual({
        CONFLICTS,
        DIGEST,
        DIGEST_CUT,
        KINDS,
        MARKERS,
        MOST_EDITS,
        MOST_LINES,
        SIDES,
        VERSIONS,
    });
    expect(MARKERS).toEqual([MARKER_OURS, MARKER_BASE, MARKER_THEIRS, MARKER_END]);
    expect(says('too_many_edits')).toBe(
        'a side differs from the base by more lines than are merged',
    );
});

test('each limit is set by its name and answered by most', () => {
    const limits = new Limits().lines(3).edits(5);
    expect([limits.mostLines(), limits.mostEdits()]).toEqual([3, 5]);
    expect([limits.edits(7).mostLines(), limits.lines(7).mostEdits()]).toEqual([3, 5]);
    const defaults = new Limits();
    expect([defaults.mostLines(), defaults.mostEdits()]).toEqual([65_536, 2_048]);
    expect(() => new Limits().lines(-1)).toThrow(new RangeError('a limit is a count, not -1'));
    expect(() => new Limits().edits(1.5)).toThrow(RangeError);
});

test('a refusal says what, which text and how much, and nothing of a text', () => {
    const many = new MergeError('too_many_lines', 'ours', 3);
    expect(many.message).toBe('ours: a text has more lines than are merged, which is 3 lines');
    expect([many.name, many.kind, many.version, many.most]).toEqual([
        'MergeError',
        'too_many_lines',
        'ours',
        3,
    ]);
    expect(new MergeError('too_many_edits', 'theirs', 1).message).toBe(
        'theirs: a side differs from the base by more lines than are merged, which is 1 line',
    );
});

test('a change on one side survives, and the same change on both is no conflict', () => {
    const base = map({ edited: 'a', kept: 'k', removed: 'r' });
    const changed = map({ added: 'n', edited: 'b', kept: 'k' });
    for (const [ours, theirs] of [
        [changed, base],
        [base, changed],
        [changed, changed],
    ] as const) {
        const merged = merge(base, ours, theirs, EQUAL);
        expect([...merged.merged]).toEqual([
            ['added', 'n'],
            ['edited', 'b'],
            ['kept', 'k'],
        ]);
        expect(merged.conflicts).toEqual([]);
    }
});

test('each way two sides disagree is a conflict of its kind, and no value is taken', () => {
    const merged = merge(
        map({ edited: 'a', 'ours-gone': 'b', 'theirs-gone': 'c' }),
        map({ added: 'x', edited: 'x', 'theirs-gone': 'x' }),
        map({ added: 'y', edited: 'y', 'ours-gone': 'y' }),
        EQUAL,
    );
    expect([...merged.merged]).toEqual([]);
    expect(merged.conflicts).toEqual([
        { key: 'added', kind: 'both_added', ours: 'x', theirs: 'y' },
        { key: 'edited', kind: 'both_edited', base: 'a', ours: 'x', theirs: 'y' },
        { key: 'ours-gone', kind: 'edited_and_deleted', deleted: 'ours', base: 'b', theirs: 'y' },
        { key: 'theirs-gone', kind: 'edited_and_deleted', deleted: 'theirs', base: 'c', ours: 'x' },
    ]);
    // A side that holds nothing has no member at all, not one that is undefined.
    expect(merged.conflicts.map((each) => Object.keys(each))).toEqual([
        ['key', 'kind', 'ours', 'theirs'],
        ['key', 'kind', 'base', 'ours', 'theirs'],
        ['key', 'kind', 'deleted', 'base', 'theirs'],
        ['key', 'kind', 'deleted', 'base', 'ours'],
    ]);
});

test('keys are settled and conflicts named in the order of the bytes of the keys', () => {
    const keys = ['b', 'B', '\uffff', '\u{1f600}', '', 'aa', 'a'];
    const side = (value: number): Map<string, number> => new Map(keys.map((key) => [key, value]));
    const ordered = ['', 'B', 'a', 'aa', 'b', '\uffff', '\u{1f600}'];
    const none = new Map<string, number>();
    expect(merge(none, side(1), side(2), EQUAL).conflicts.map((each) => each.key)).toEqual(ordered);
    expect([...merge(none, side(1), side(1), EQUAL).merged.keys()]).toEqual(ordered);
});

test('values of JSON are the same whatever order an object writes its members in', () => {
    const same = (a: unknown, b: unknown): boolean => EQUAL.same(a, b);
    expect(same({ a: 1, b: [true, null] }, { b: [true, null], a: 1 })).toBe(true);
    expect(same([1, [2, { a: 'x' }]], [1, [2, { a: 'x' }]])).toBe(true);
    expect(same(null, null)).toBe(true);
    expect(same('1', '1')).toBe(true);
    for (const [a, b] of [
        [1, '1'],
        [null, 0],
        [null, {}],
        [{}, null],
        [0, {}],
        [{}, []],
        [[], {}],
        [
            [1, 2],
            [2, 1],
        ],
        [[1], [1, 2]],
        [[1, 2], [1]],
        [{ a: 1 }, { a: 2 }],
        [{ a: 1 }, { b: 1 }],
        [{ a: 1 }, { a: 1, b: 2 }],
        [{ a: 1, b: 2 }, { a: 1 }],
        [{ a: undefined }, { b: undefined }],
        [true, false],
    ] as const) {
        expect(same(a, b), JSON.stringify([a, b])).toBe(false);
    }
    expect(EQUAL.changed('key', 1, 1)).toBe(false);
    expect(EQUAL.changed('key', 1, 2)).toBe(true);
    expect(EQUAL.changed('key', undefined, 1)).toBe(true);
    expect(EQUAL.changed('key', 1, undefined)).toBe(true);
});

test('a judge decides what a change is, and is never asked about a key neither holds', () => {
    const asked: [string, unknown, unknown][] = [];
    // A judge to whom everything changed and nothing is the same.
    const restless: Judge<string, string> = {
        changed: (key, base, side) => {
            asked.push([key, base, side]);
            return true;
        },
        same: () => false,
    };
    const [none, one] = [new Map<string, string>(), map({ key: 'a' })];
    expect([...merge(none, one, none, restless).merged]).toEqual([['key', 'a']]);
    expect([...merge(none, none, one, restless).merged]).toEqual([['key', 'a']]);
    expect(asked).toEqual([
        ['key', undefined, 'a'],
        ['key', undefined, 'a'],
    ]);
    // Both removed it: there is nothing to choose between.
    expect(merge(one, none, none, restless)).toEqual({ merged: new Map(), conflicts: [] });
    // Both hold it as the base does, and the judge calls that a change to values that differ.
    expect(merge(one, one, one, restless).conflicts).toEqual([
        { key: 'key', kind: 'both_edited', base: 'a', ours: 'a', theirs: 'a' },
    ]);
    // A value that is undefined is a key that is not held.
    const hollow = new Map<string, string | undefined>([['key', undefined]]);
    expect(merge(hollow, hollow, hollow, EQUAL)).toEqual({ merged: new Map(), conflicts: [] });
});

test('a base of digests is judged by the digest of each side', () => {
    const byLength: Judge<number, string> = {
        changed: (_key, base, side) => base !== side?.length,
        same: (a, b) => a[0] === b[0],
    };
    const merged = merge(
        map({ alike: 1, apart: 1, still: 3 }),
        map({ alike: 'xy', apart: 'xy', still: 'abc' }),
        map({ alike: 'xz', apart: 'yz', still: 'xyz' }),
        byLength,
    );
    expect([...merged.merged]).toEqual([
        ['alike', 'xy'],
        ['still', 'abc'],
    ]);
    expect(merged.conflicts).toEqual([
        { key: 'apart', kind: 'both_edited', base: 1, ours: 'xy', theirs: 'yz' },
    ]);
});

test('texts merge to their parts, and to a text where every part is settled', () => {
    const merged = mergeText('a\nb\nc\n', 'A\nb\nc\n', 'a\nb\nC\n');
    expect(merged.hunks()).toEqual([clean('A\nb\nC\n')]);
    expect([merged.clean, merged.text()]).toEqual([true, 'A\nb\nC\n']);
    const fought = mergeText('a\nb\nc\n', 'a\nX\nc\n', 'a\nY\nc\n');
    expect(fought.hunks()).toEqual([clean('a\n'), conflict('b\n', 'X\n', 'Y\n'), clean('c\n')]);
    expect([fought.clean, fought.text()]).toEqual([false, undefined]);
    const empty = mergeText('', '', '');
    expect([empty.hunks(), empty.clean, empty.text()]).toEqual([[], true, '']);
    expect(empty.written({ ours: 'o', theirs: 't' })).toBe('');
    // A conflict that is the last part is no text either.
    expect(mergeText('a', 'b', 'c').text()).toBeUndefined();
});

test('a line is its characters with its line end', () => {
    const hunks = (base: string, ours: string, theirs: string): readonly Hunk[] =>
        mergeText(base, ours, theirs).hunks();
    expect(hunks('a\nb\n', 'a\nB\n', 'a\r\nb\n')).toEqual([
        conflict('a\nb\n', 'a\nB\n', 'a\r\nb\n'),
    ]);
    expect(hunks('a\nb\nc\n', 'a\nb\nC\n', 'a\r\nb\nc\n')).toEqual([clean('a\r\nb\nC\n')]);
    expect(hunks('a\rb\n', 'a\rb\n', 'a\rB\n')).toEqual([clean('a\rB\n')]);
    expect(hunks('a\nb', 'a\nb\n', 'a\nb')).toEqual([clean('a\nb\n')]);
    expect(hunks('a\nb', 'a\nb\n', 'a\nB')).toEqual([clean('a\n'), conflict('b', 'b\n', 'B')]);
    expect(hunks('a\n', '', '')).toEqual([]);
    expect(hunks('a\nb\n', 'X\nb\n', 'a\nnew\nb\n')).toEqual([
        conflict('a\n', 'X\n', 'a\nnew\n'),
        clean('b\n'),
    ]);
});

test('a conflict is written between markers with their labels', () => {
    const merged = new TextMerge([clean('a\n'), conflict('b\n', 'X\n', 'Y\n'), clean('c\n')]);
    expect(merged.clean).toBe(false);
    expect(merged.written({ ours: 'mine', theirs: 'yours' })).toBe(
        'a\n<<<<<<< mine\nX\n=======\nY\n>>>>>>> yours\nc\n',
    );
    expect(merged.written({ ours: 'mine', theirs: 'yours', base: 'before' })).toBe(
        'a\n<<<<<<< mine\nX\n||||||| before\nb\n=======\nY\n>>>>>>> yours\nc\n',
    );
    // An empty label is a marker alone, and a label is one line.
    expect(merged.written({ ours: '', theirs: 'yours\nmore', base: '' })).toBe(
        'a\n<<<<<<<\nX\n|||||||\nb\n=======\nY\n>>>>>>> yours\nc\n',
    );
    expect(merged.written({ ours: 'a\rb', theirs: '\nc', base: 'd\r\ne' })).toBe(
        'a\n<<<<<<< a\nX\n||||||| d\nb\n=======\nY\n>>>>>>>\nc\n',
    );
});

test('a marker ends as the first line that has a line end does', () => {
    const written = (...hunks: Hunk[]): string =>
        new TextMerge(hunks).written({ ours: 'o', theirs: 't', base: 'b' });
    expect(written(clean('a\r\n'), conflict('b\n', 'X\n', 'Y\n'))).toBe(
        'a\r\n<<<<<<< o\r\nX\n||||||| b\r\nb\n=======\r\nY\n>>>>>>> t\r\n',
    );
    // A conflict is read in the order it is written: ours, the base, theirs.
    expect(written(conflict('b\n', 'X\r\n', 'Y\n'))).toBe(
        '<<<<<<< o\r\nX\r\n||||||| b\r\nb\n=======\r\nY\n>>>>>>> t\r\n',
    );
    expect(written(conflict('b\r\n', 'X', 'Y\n'))).toBe(
        '<<<<<<< o\r\nX\r\n||||||| b\r\nb\r\n=======\r\nY\n>>>>>>> t\r\n',
    );
    expect(written(conflict('b', 'X', 'Y\r\n'))).toBe(
        '<<<<<<< o\r\nX\r\n||||||| b\r\nb\r\n=======\r\nY\r\n>>>>>>> t\r\n',
    );
    expect(written(conflict('b\n', 'X', 'Y\r\n'))).toBe(
        '<<<<<<< o\nX\n||||||| b\nb\n=======\nY\r\n>>>>>>> t\n',
    );
    // A text that starts with a line end has nothing before it.
    expect(written(conflict('', '\nX\r\n', ''))).toBe(
        '<<<<<<< o\n\nX\r\n||||||| b\n=======\n>>>>>>> t\n',
    );
    // No line has a line end: each part is given one before the marker after it, and so is a
    // settled part.
    expect(written(clean('a'), conflict('b', 'X', 'Y'))).toBe(
        'a\n<<<<<<< o\nX\n||||||| b\nb\n=======\nY\n>>>>>>> t\n',
    );
    expect(written(conflict('', '', ''))).toBe('<<<<<<< o\n||||||| b\n=======\n>>>>>>> t\n');
});

test('texts past a limit are refused by the limit and the text', () => {
    const within = (lines: number, edits: number): { limits: Limits } => ({
        limits: new Limits(lines, edits),
    });
    const lines = 'too_many_lines';
    expect(refused(() => mergeText('a\nb\nc', '', '', within(2, 9)))).toEqual([lines, 'base', 2]);
    expect(refused(() => mergeText('', 'a\nb\nc\n', '', within(2, 9)))).toEqual([lines, 'ours', 2]);
    expect(refused(() => mergeText('', '', 'a\nb\nc\n', within(2, 9)))).toEqual([
        lines,
        'theirs',
        2,
    ]);
    expect(refused(() => mergeText('a', '', '', within(0, 9)))).toEqual([lines, 'base', 0]);
    expect(mergeText('a\nb\n', 'a\nb', 'a\nb\n', within(2, 9)).clean).toBe(true);
    expect(mergeText('', '', '', within(0, 0)).clean).toBe(true);
    const edits = 'too_many_edits';
    expect(refused(() => mergeText('a\n', 'b\n', 'a\n', within(9, 1)))).toEqual([edits, 'ours', 1]);
    expect(refused(() => mergeText('a\n', 'a\n', 'b\n', within(9, 1)))).toEqual([
        edits,
        'theirs',
        1,
    ]);
    expect(refused(() => mergeText('a\n', 'b\n', 'c\n', within(9, 1)))).toEqual([edits, 'ours', 1]);
    expect(refused(() => mergeText('a\n', '', 'a\n', within(9, 0)))).toEqual([edits, 'ours', 0]);
    expect(mergeText('a\n', 'b\n', 'c\n', within(9, 2)).clean).toBe(false);
    expect(mergeText('a\n', 'a\n', 'a\n', within(1, 0)).clean).toBe(true);
    expect(() => refused(() => mergeText('', '', ''))).toThrow('nothing was refused');
    expect(() => refused(() => new Limits(-1))).toThrow(RangeError);
});

test('a merge that is printed shows whether it is clean and nothing a text says', () => {
    const merged = mergeText('a\n', 'hunter2\n', 'swordfish\n');
    expect(inspect(merged)).toBe('TextMerge { clean: false }');
    expect(JSON.stringify(merged)).toBe('{"clean":false}');
});

test('the laws of a merge hold over small texts and maps', () => {
    const lines = ['a\n', 'b\n', 'a\r\n', '\n'];
    const texts = ['', 'z', ...lines, ...lines.flatMap((one) => lines.map((two) => one + two))];
    const swapped = (hunk: Hunk): Hunk =>
        hunk.kind === 'clean' ? hunk : conflict(hunk.base, hunk.theirs, hunk.ours);
    for (const base of texts) {
        for (const ours of texts) {
            expect(mergeText(ours, ours, ours).text()).toBe(ours);
            expect(mergeText(base, ours, base).text()).toBe(ours);
            expect(mergeText(base, base, ours).text()).toBe(ours);
            expect(mergeText(base, ours, ours).text()).toBe(ours);
            for (const theirs of ['', 'b\n', 'a\nb\n', 'a\r\n', 'z']) {
                const [one, other] = [mergeText(base, ours, theirs), mergeText(base, theirs, ours)];
                expect(other.hunks().map(swapped)).toEqual(one.hunks());
            }
        }
    }
    const held: Record<string, number>[] = [{}, { a: 1 }, { a: 2 }, { b: 1 }, { a: 1, b: 1 }];
    const maps = held.map((each) => map(each));
    const other = (side: string | undefined): string | undefined =>
        side === undefined ? undefined : SIDES.find((each) => each !== side);
    for (const base of maps) {
        for (const ours of maps) {
            expect(merge(ours, ours, ours, EQUAL)).toEqual({ merged: ours, conflicts: [] });
            expect(merge(base, ours, base, EQUAL)).toEqual({ merged: ours, conflicts: [] });
            expect(merge(base, base, ours, EQUAL)).toEqual({ merged: ours, conflicts: [] });
            for (const theirs of maps) {
                const one = merge(base, ours, theirs, EQUAL);
                const back = merge(base, theirs, ours, EQUAL);
                expect(back.merged).toEqual(one.merged);
                expect(
                    back.conflicts.map((each) => [
                        each.key,
                        each.kind,
                        each.base,
                        each.theirs,
                        each.ours,
                        other(each.deleted),
                    ]),
                ).toEqual(
                    one.conflicts.map((each) => [
                        each.key,
                        each.kind,
                        each.base,
                        each.ours,
                        each.theirs,
                        each.deleted,
                    ]),
                );
            }
        }
    }
});
