import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { KINDS, says } from '../src/error.ts';
import { Heights, LEVELS } from '../src/heights.ts';
import {
    ACTIVATIONS,
    AREAS,
    AXES,
    Asking,
    BY_HAND,
    DIRECTIONS,
    EDGES,
    FOCUSES,
    KEYS,
    type Key,
    Leaving,
    List,
    MOST_DRAWN,
    MOST_HEIGHT,
    MOST_KEPT,
    MOST_NAME,
    MOST_PREFIX,
    MOST_ROWS,
    type Mark,
    Notices,
    PartsError,
    type Pressed,
    ROLES,
    STATES,
    STEPS,
    Tabs,
    UNCOPIED,
    UNKEPT,
    URGENCIES,
    WAYS,
    type Walked,
    dialogAttributes,
    fieldAttributes,
    id,
    markOf,
    region,
    settle,
    stepOf,
    towards,
    written,
} from '../src/index.ts';
import { MOST_NUMBER } from '../src/mark.ts';
import { AGAIN } from '../src/notice.ts';
import { joined, within } from '../src/walks.ts';

/** The rows `a`, `b`, `c` and so on, as many as `text` has letters, each ten high. */
function listed(text: string): List {
    return new List('l', 'listbox', Array.from(text), { guess: 10 });
}

/** What a step came to: the key of the row, or the end it led past. */
function came(walked: Walked | undefined): string | undefined {
    return walked?.to?.key ?? walked?.past;
}

/** `key` pressed with Shift. */
function shifted(key: Key): Pressed {
    return { key, shift: true };
}

/** The kind and the place `made` is refused by. */
function refused(made: () => unknown): unknown {
    try {
        return made();
    } catch (error) {
        return error instanceof PartsError ? [error.kind, error.at] : error;
    }
}

test('each table is the crate’s', () => {
    expect({
        ACTIVATIONS,
        AGAIN,
        AREAS,
        AXES,
        BY_HAND,
        DIRECTIONS,
        EDGES,
        FOCUSES,
        KEYS,
        KINDS: KINDS.map((kind) => [kind, says(kind)]),
        LEVELS,
        MOST_DRAWN,
        MOST_HEIGHT,
        MOST_KEPT,
        MOST_NAME,
        MOST_PREFIX,
        MOST_ROWS,
        ROLES: Array.from(ROLES, ([role, { list, row }]) => [role, list, row]),
        STATES,
        STEPS,
        UNCOPIED,
        UNKEPT,
        URGENCIES,
        WAYS,
    }).toEqual(tables('parts'));
});

test('a refusal says what is wrong and where', () => {
    const twice = new PartsError('twice', 2);
    expect([twice.name, twice.message]).toEqual(['PartsError', 'a key is in the list twice, at 2']);
    expect(twice.said.id).toBe('parts.placed');
    const empty = new PartsError('empty');
    expect([empty.message, empty.said.id]).toEqual([
        'the list has nothing in it',
        'parts.kind.empty',
    ]);
});

test('heights are summed and found again', () => {
    const heights = new Heights([10, 20, 30, 40, 50]);
    const before = (): number[] => [0, 1, 2, 3, 4, 5].map((at) => heights.before(at));
    expect(before()).toEqual([0, 10, 30, 60, 100, 150]);
    expect(heights.total()).toBe(150);
    const found = [-1, 0, 9, 10, 29, 30, 99, 100, 149, 150, 9_999];
    expect(found.map((offset) => heights.at(offset))).toEqual([0, 0, 0, 1, 1, 2, 3, 4, 4, 4, 4]);
    heights.set(1, 5);
    heights.set(4, 60);
    expect(before()).toEqual([0, 10, 15, 45, 85, 145]);
    expect([heights.of(1), heights.of(4), heights.of(5)]).toEqual([5, 60, 0]);
    const none = new Heights([]);
    expect([none.total(), none.at(5), none.before(0)]).toEqual([0, 0, 0]);
});

test('walks that touch are one', () => {
    const near = { from: 0, end: 2 };
    const next = { from: 2, end: 5 };
    const far = { from: 3, end: 5 };
    expect(joined([near], far)).toEqual([near, far]);
    expect(joined([far], near)).toEqual([far, near]);
    expect(joined([near], next)).toEqual([{ from: 0, end: 5 }]);
    expect(joined([next], near)).toEqual([{ from: 0, end: 5 }]);
    expect(joined([{ from: 0, end: 9 }], next)).toEqual([{ from: 0, end: 9 }]);
    expect(joined([next], { from: 0, end: 9 })).toEqual([{ from: 0, end: 9 }]);
    expect([1, 2, 4, 5].map((at) => within(next, at))).toEqual([false, true, true, false]);
});

test('a list holds the most rows and no more', () => {
    const keys = Array.from({ length: MOST_ROWS }, (_, at) => String(at));
    const long = new List('l', 'list', keys, { guess: 10 });
    expect(long.height).toBe(10_485_760);
    expect(long.measure('0', 20)).toBe(true);
    expect(long.draw({ top: 5_000_010, height: 25 })).toEqual({
        first: 500_000,
        end: 500_003,
        before: 5_000_010,
        after: 5_485_730,
        kept: 0,
    });
    // However far beyond the view they are, those in it are drawn.
    const low = new List('l', 'list', keys.slice(0, 2_000), { guess: 1 });
    const near = (top: number, height: number, beyond: number): unknown => {
        const { first, end } = low.draw({ top, height, beyond });
        return [first, end];
    };
    expect(near(1_000, 10, 100)).toEqual([900, 1_111]);
    expect(near(1_000, 10, 600)).toEqual([756, 1_256]);
    expect(near(1_985, 10, 600)).toEqual([1_500, 2_000]);
    expect(near(1_000, 800, 600)).toEqual([1_000, 1_500]);
    expect(near(20, 10, 600)).toEqual([0, 500]);
    const more = (): unknown => new List('l', 'list', [...keys, 'more'], { guess: 10 });
    expect(refused(more)).toEqual(['many', undefined]);
    expect(refused(() => listed('aba'))).toEqual(['twice', 2]);
});

test('only what is near the view is drawn, with the row Tab reaches', () => {
    const list = listed('abcdefghij');
    expect(list.draw({ top: 5, height: 25, beyond: 15 })).toEqual({
        first: 0,
        end: 5,
        before: 0,
        after: 50,
        kept: undefined,
    });
    list.go('e');
    const kept = (top: number): number | undefined => list.draw({ top, height: 20 }).kept;
    // Drawn from its first place, and gone just past its last.
    expect([kept(40), kept(20), kept(19), kept(50)]).toEqual([undefined, undefined, 4, 4]);
    expect(listed('').draw({ top: 0, height: 25 })).toEqual({
        first: 0,
        end: 0,
        before: 0,
        after: 0,
        kept: undefined,
    });
});

test('a row is never nothing high, and at most as high as is held', () => {
    const list = new List('l', 'menu', ['a', 'b'], { guess: 0 });
    expect(list.height).toBe(2);
    expect(list.measure('a', 0.2)).toBe(false);
    expect(list.measure('a', 10.6)).toBe(true);
    expect(list.top('b')).toBe(11);
    expect(list.measure('a', 2 ** 30)).toBe(true);
    expect(list.top('b')).toBe(MOST_HEIGHT);
    expect([list.top('x'), list.measure('x', 5)]).toEqual([undefined, false]);
});

test('a list is walked, and says where a step leads past its ends', () => {
    const list = listed('abcdefghij');
    const at = (...keys: readonly Key[]): (string | undefined)[] =>
        keys.map((key) => came(list.press(key, 25)));
    expect(at('ArrowUp', 'ArrowUp', 'ArrowDown', 'ArrowDown')).toEqual(['a', 'start', 'b', 'c']);
    expect(at('PageDown', 'PageUp', 'PageUp', 'PageUp')).toEqual(['e', 'b', 'a', 'start']);
    expect(at('Home', 'End', 'End', 'ArrowDown')).toEqual(['a', 'j', 'j', 'end']);
    expect(at('PageDown', 'ArrowUp', 'PageDown', 'Home')).toEqual(['end', 'i', 'j', 'a']);
    expect(at('ArrowLeft', 'ArrowRight', 'Enter', ' ')).toEqual(
        Array.from('----', () => undefined),
    );
    expect([list.press('PageDown', 1), list.press('PageUp', 1)].map(came)).toEqual(['b', 'a']);
    expect(list.active).toBe('a');
    expect(listed('abc').step('last', 10)).toEqual({ to: { key: 'c', id: 'l-c', focus: true } });
    const empty = listed('');
    const past = STEPS.map((step) => empty.step(step, 10));
    expect(past).toEqual(STEPS.map((step) => ({ past: towards(step) })));
    expect(STEPS.map(towards)).toEqual(['start', 'end', 'start', 'end', 'start', 'end']);
    expect(listed('abc').active).toBeUndefined();
});

test('a step from a row that is filtered out goes to the nearest there is', () => {
    const order = Array.from('abcdefg');
    const from = (key: string, step: (typeof STEPS)[number]): unknown => {
        const list = listed('bcf');
        list.go('b');
        return came(list.stepFrom(key, order, step, 10));
    };
    const all = (key: string): unknown[] => STEPS.map((step) => from(key, step));
    // In the order of the steps: previous, next, first, last, and a page back and on.
    expect(all('d')).toEqual(['c', 'f', 'b', 'f', 'c', 'f']);
    expect(all('a')).toEqual(['start', 'b', 'b', 'f', 'start', 'b']);
    expect(all('g')).toEqual(['f', 'end', 'b', 'f', 'f', 'end']);
    // One that is in the list is walked on from, and one that nobody knows is no place to go on from.
    expect(all('c')).toEqual(['b', 'f', 'b', 'f', 'b', 'f']);
    expect(all('x')).toEqual(['start', 'c', 'b', 'f', 'start', 'c']);
    const list = listed('bcf');
    list.go('b');
    list.stepFrom('g', order, 'next', 10);
    expect(list.active).toBe('b');
    list.stepFrom('d', order, 'next', 10);
    expect(list.active).toBe('f');
});

/** A list of the rows `text` in which several may be chosen. */
function several(text: string): List {
    return new List('l', 'listbox', Array.from(text), { guess: 10, several: true });
}

test('Shift chooses the rows that are walked over', () => {
    const list = several('abcdefgh');
    const walk = (...keys: readonly Pressed[]): string => {
        for (const key of keys) {
            list.press(key, 25);
        }
        return list.chosen().join('');
    };
    const [up, down] = [shifted('ArrowUp'), shifted('ArrowDown')];
    // From a list in which none is active, the row that is gone to.
    expect(walk(down)).toBe('a');
    expect(walk(down, down)).toBe('abc');
    // A step back lets go of a row, and the row it began at stays, past an end too.
    expect([walk(up), walk(up), walk(up)]).toEqual(['ab', 'a', 'a']);
    // Walked on without it, and begun anew.
    expect(walk('ArrowDown', 'ArrowDown', 'ArrowDown')).toBe('a');
    expect([walk(down), walk(up, up)]).toEqual(['ade', 'acd']);
    expect([walk(shifted('End')), walk('ArrowDown', up)]).toEqual(['adefgh', 'adefg']);
    expect([walk('Home'), walk(shifted('PageDown'))]).toEqual(['adefg', 'abcdefg']);
    expect(walk(shifted('Home'))).toBe('adefg');
    // At an end there is no row to walk over, and none is chosen.
    list.choose(undefined);
    list.go('h');
    expect(walk(down)).toBe('');
});

test('what Shift chose stays as the list changes', () => {
    const list = several('abcdef');
    list.go('b');
    list.press(shifted('ArrowDown'), 25);
    // The focus came to the row that was walked to, which begins nothing.
    list.go('c');
    list.press(shifted('ArrowUp'), 25);
    expect(list.chosen()).toEqual(['b']);
    list.press(shifted('ArrowDown'), 25);
    list.press(shifted('ArrowDown'), 25);
    expect(list.chosen()).toEqual(['b', 'c', 'd']);
    expect(list.isChosen('x')).toBe(false);
    // `c` is filtered out: it stays chosen, and is not in the list.
    list.change(Array.from('fdba'), 0);
    expect([list.chosen(), list.active]).toEqual([['d', 'b'], 'd']);
    expect(['c', 'a', 'x'].map((key) => list.isChosen(key))).toEqual([true, false, false]);
    list.press(shifted('ArrowUp'), 25);
    expect(list.chosen()).toEqual(['f', 'd', 'b']);
    list.resume(list.mark({ top: 0, height: 25 }), 25);
    list.stepChoosing('last', 25);
    expect(list.chosen()).toEqual(['f', 'd', 'b', 'a']);
    list.stepChoosing('first', 25);
    expect(list.chosen()).toEqual(['f', 'd', 'b']);
});

test('what Shift chose stays where nothing is active in a list that is come back to', () => {
    const list = several('abcdef');
    list.go('b');
    list.press(shifted('ArrowDown'), 25);
    list.resume(marked(undefined, 0, 0, 0, 'abc'), 25);
    expect([list.active, list.chosen()]).toEqual([undefined, ['b', 'c']]);
    // Choosing begins anew at the row that is gone to.
    list.press(shifted('ArrowDown'), 25);
    expect(list.chosen()).toEqual(['a', 'b', 'c']);
});

test('a row is chosen and let go of', () => {
    const one = listed('abcd');
    one.toggle('b');
    one.toggle('c');
    expect(one.chosen()).toEqual(['c']);
    one.toggle('c');
    expect(one.chosen()).toEqual([]);
    // Shift is not a key of a list in which one row is chosen.
    one.go('a');
    expect([one.press(shifted('ArrowDown'), 25), one.active]).toEqual([undefined, 'a']);
    one.choose('d');
    expect([came(one.stepChoosing('next', 25)), one.chosen()]).toEqual(['b', ['b']]);
    expect([came(one.stepChoosing('next', 25)), one.chosen()]).toEqual(['c', ['c']]);
    expect([came(one.stepChoosing('last', 25)), came(one.stepChoosing('next', 25))]).toEqual([
        'd',
        'end',
    ]);
    expect(one.chosen()).toEqual(['d']);

    const many = several('abcd');
    many.toggle('a');
    many.go('b');
    many.stepChoosing('next', 25);
    many.toggle('b');
    expect(many.chosen()).toEqual(['a', 'c']);
    many.stepChoosing('next', 25);
    expect(many.chosen()).toEqual(['a', 'c', 'd']);
    many.choose('b');
    expect(many.chosen()).toEqual(['b']);
    many.choose(undefined);
    expect(many.chosen()).toEqual([]);
    expect(many.attributes()['aria-multiselectable']).toBe('true');
});

test('rows that hold links leave them links', () => {
    const links = new List('l', 'links', ['a', 'b'], { guess: 10 });
    links.go('b');
    expect(links.attributes()).toEqual({ id: 'l', role: 'list' });
    expect(links.row('b')).toEqual({
        role: 'listitem',
        'aria-posinset': '2',
        'aria-setsize': '2',
    });
    expect(links.link('b')).toEqual({ id: 'l-b', tabindex: '0' });
    expect(links.link('a')).toEqual({ id: 'l-a', tabindex: '-1' });
    expect([links.link('x'), listed('a').link('a')]).toEqual([undefined, undefined]);
});

test('arrows follow the direction that is shown', () => {
    const steps = (axis: 'vertical' | 'horizontal', direction: 'ltr' | 'rtl'): unknown[] =>
        (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home'] as const).map((key) =>
            stepOf(key, axis, direction),
        );
    const none = undefined;
    expect(steps('vertical', 'ltr')).toEqual(['previous', 'next', none, none, 'first']);
    expect(steps('vertical', 'rtl')).toEqual(['previous', 'next', none, none, 'first']);
    expect(steps('horizontal', 'ltr')).toEqual([none, none, 'previous', 'next', 'first']);
    expect(steps('horizontal', 'rtl')).toEqual([none, none, 'next', 'previous', 'first']);
});

test('a list whose rows are side by side is walked the way it is shown', () => {
    const across = (direction: 'ltr' | 'rtl'): List =>
        new List('l', 'listbox', ['a', 'b', 'c'], { guess: 10, across: direction });
    const [ltr, rtl] = [across('ltr'), across('rtl')];
    ltr.go('b');
    rtl.go('b');
    expect([ltr, rtl].map((one) => came(one.press('ArrowLeft', 10)))).toEqual(['a', 'c']);
    expect(ltr.press('ArrowDown', 10)).toBeUndefined();
    expect(ltr.attributes()['aria-orientation']).toBe('horizontal');
    expect(listed('a').attributes()).toEqual({
        id: 'l',
        role: 'listbox',
        'aria-orientation': 'vertical',
    });
});

test('the active row is brought into view', () => {
    const list = listed('abcdefghij');
    const reveal = (top: number, height: number): unknown => list.reveal({ top, height });
    expect(reveal(50, 25)).toBeUndefined();
    list.go('c');
    expect([reveal(0, 25), reveal(5, 25), reveal(0, 30)]).toEqual([5, undefined, undefined]);
    expect([reveal(20, 25), reveal(21, 25)]).toEqual([undefined, 20]);
    expect([reveal(0, 5), reveal(20, 5), reveal(20, 10)]).toEqual([20, undefined, undefined]);
});

test('a row that is gone hands it to its neighbour', () => {
    const heir = (to: string): unknown => {
        const list = listed('abcdef');
        list.go('c');
        const { top, moved, emptied } = list.change(Array.from(to), 23);
        return [top, moved?.key, emptied, list.active];
    };
    expect(heir('abdef')).toEqual([20, 'd', false, 'd']);
    expect(heir('fba')).toEqual([0, 'f', false, 'f']);
    expect(heir('ab')).toEqual([10, 'b', false, 'b']);
    expect(heir('xyz')).toEqual([0, 'x', false, 'x']);
    expect(heir('')).toEqual([0, undefined, true, undefined]);
    expect(heir('cab')).toEqual([3, undefined, false, 'c']);
    // The empty text is a key as any other, and stands for no row that is gone.
    const named = new List('l', 'list', ['a', 'b'], { guess: 10 });
    named.go('b');
    expect(named.change(['x', ''], 0).moved?.key).toBe('x');
    const idle = listed('ab').change([], 0);
    expect(idle).toEqual({ top: 0, moved: undefined, emptied: false });
});

/** A mark of the rows `text`, each ten high, scrolled `into` the first. */
function marked(
    active: string | undefined,
    at: number,
    first: number,
    into: number,
    text: string,
): Mark {
    return { active, at, first, into, rows: Array.from(text, (key) => ({ key, height: 10 })) };
}

test('a list says where a person is in it', () => {
    const list = listed('abcdefghij');
    const at = (top: number, height: number): Mark => list.mark({ top, height, beyond: 900 });
    expect(at(23, 25)).toEqual(marked(undefined, 0, 2, 3, 'cde'));
    list.go('i');
    expect(at(20, 20)).toEqual(marked('i', 8, 2, 0, 'cd'));
    expect(at(20, 21)).toEqual(marked('i', 8, 2, 0, 'cde'));
    expect(at(60, 0)).toEqual(marked('i', 8, 6, 0, 'g'));
    expect(at(900, 25)).toEqual(marked('i', 8, 9, 810, 'j'));
    expect(at(-5, 25).into).toBe(0);
    list.measure('c', 900);
    expect(at(15, 25).rows).toEqual([
        { key: 'b', height: 10 },
        { key: 'c', height: 900 },
    ]);
    const keys = Array.from({ length: 2_000 }, (_, row) => String(row));
    const low = new List('l', 'list', keys, { guess: 0 });
    const drawn = low.mark({ top: 7, height: 1_000 }).rows;
    expect([drawn.length, drawn[0]?.key]).toEqual([MOST_DRAWN, '7']);
});

test('a list made anew is come back to before a row is measured', () => {
    const keys = Array.from({ length: 5_000 }, (_, row) => String(row));
    const left = new List('l', 'list', keys, { guess: 20 });
    // Rows of unlike heights, from 20 to 109.
    for (const [row, key] of keys.entries()) {
        left.measure(key, 20 + ((row * 37) % 90));
    }
    left.go('4991');
    const top = (left.top('4991') ?? 0) - 311;
    // As an application keeps it, and reads it again.
    const kept = JSON.stringify(left.mark({ top, height: 600 }));
    const mark = markOf(JSON.parse(kept)) ?? marked(undefined, 0, 0, 0, '');
    expect(mark.rows.length).toBeLessThan(20);

    const anew = new List('l', 'list', keys, { guess: 20 });
    const back = anew.resume(mark, 600);
    expect([back.moved, back.emptied, anew.active]).toEqual([undefined, false, '4991']);
    expect(anew.top('4991')).toBe(back.top + 311);
    expect(anew.mark({ top: back.top, height: 600 })).toEqual(mark);
    const then = left.draw({ top, height: 600 });
    const { first, end, kept: held } = anew.draw({ top: back.top, height: 600 });
    expect([first, end, held]).toEqual([then.first, then.end, undefined]);
    // There is room below for the row to stand there.
    expect(back.top + 600).toBeLessThanOrEqual(anew.height);
});

test('a neighbour stands where a row that is gone stood', () => {
    const back = (text: string, mark: Mark, height = 25): unknown => {
        const { top, moved, emptied } = listed(text).resume(mark, height);
        return [top, moved?.key, emptied];
    };
    const stood = marked('e', 4, 3, 4, 'def');
    expect(back('abcdefghij', stood)).toEqual([34, undefined, false]);
    expect(back('abcdfghij', stood)).toEqual([34, 'f', false]);
    // With none after it, and with none of them there.
    expect(back('abcdghij', stood)).toEqual([24, 'd', false]);
    expect(back('abcghijk', stood)).toEqual([34, 'h', false]);
    expect(back('ab', stood)).toEqual([0, 'b', false]);
    expect(back('a', stood)).toEqual([0, 'a', false]);
    expect(back('', stood)).toEqual([0, undefined, true]);
    expect(back('', marked(undefined, 0, 0, 0, ''))).toEqual([0, undefined, false]);
    // Partly past the top of the view, which another in its place is not.
    const past = marked('d', 3, 3, 4, 'def');
    expect(back('abcdefghij', past)).toEqual([34, undefined, false]);
    expect(back('abcefghijk', past)).toEqual([30, 'e', false]);
    expect(back('xabcefghij', past)).toEqual([40, 'e', false]);
    const none = marked(undefined, 0, 3, 4, 'def');
    expect(back('abcefghijk', none)).toEqual([30, undefined, false]);
    // Out of view, where the rows that were in it are kept.
    const away = marked('b', 1, 5, 4, 'fgh');
    expect(back('abcdefghij', away)).toEqual([54, undefined, false]);
    expect(back('acdefghijk', away)).toEqual([44, 'c', false]);
    expect(back('fgh', marked('b', 9, 0, 4, 'fgh'))).toEqual([4, 'h', false]);
    const low = marked('e', 4, 2, 0, 'cdefg');
    expect(back('abcd', low)).toEqual([10, 'd', false]);
    expect(back('efghij', low)).toEqual([0, undefined, false]);
    // In a view too low for the place it stood at.
    expect(back('abcdefghij', low, 21)).toEqual([20, undefined, false]);
    expect(back('abcdefghij', low, 20)).toEqual([30, undefined, false]);
    expect(back('abcdefghij', low, 5)).toEqual([40, undefined, false]);
});

test('what is no mark is not read as one', () => {
    const mark = {
        active: 'a',
        at: MOST_NUMBER,
        first: 0,
        into: 4,
        rows: [{ key: 'a', height: 2 }],
    };
    expect(markOf(mark)).toEqual(mark);
    const none = { at: 0, first: 0, into: 0, rows: [] };
    expect(markOf(none)).toEqual({ ...none, active: undefined });
    for (const other of [
        null,
        undefined,
        7,
        'mark',
        {},
        { ...mark, active: 7 },
        { ...mark, active: null },
        { ...mark, at: '1' },
        { ...mark, at: MOST_NUMBER + 1 },
        { ...mark, first: 1.5 },
        { ...mark, into: -1 },
        { ...mark, rows: 'ab' },
        { ...mark, rows: [7] },
        { ...mark, rows: [null] },
        { ...mark, rows: [...mark.rows, { key: 'b' }] },
        { ...mark, rows: [{ key: 'b', height: Number.NaN }] },
        { ...mark, rows: [{ key: 1, height: 2 }] },
    ]) {
        expect(markOf(other)).toBeUndefined();
    }
});

test('a mark with no active row leaves none active', () => {
    const list = listed('abcdefghij');
    list.go('c');
    const back = list.resume(marked(undefined, 0, 3, 4, 'def'), 25);
    expect(back).toEqual({ top: 34, moved: undefined, emptied: false });
    expect(list.active).toBeUndefined();
});

test('a list keeps the rows it was given, whatever becomes of theirs', () => {
    const keys = ['a', 'b'];
    const list = new List('l', 'list', keys, { guess: 10 });
    keys.pop();
    expect(list.keys).toEqual(['a', 'b']);
    const next = ['b', 'c'];
    list.change(next, 0);
    next.pop();
    expect(list.keys).toEqual(['b', 'c']);
    expect(refused(() => list.change(['a', 'a'], 0))).toEqual(['twice', 1]);
    expect([list.place('c'), list.place('a')]).toEqual([1, undefined]);
});

test('a row says its place, and one of them is reached by Tab', () => {
    const list = listed('ab');
    expect(list.row('a')).toEqual({
        id: 'l-a',
        role: 'option',
        'aria-posinset': '1',
        'aria-setsize': '2',
        tabindex: '0',
        'aria-selected': 'false',
    });
    list.go('b');
    list.choose('b');
    expect(list.row('a')?.['tabindex']).toBe('-1');
    expect([list.row('b')?.['tabindex'], list.row('b')?.['aria-selected']]).toEqual(['0', 'true']);
    expect(list.row('x')).toBeUndefined();
    const plain = new List('p', 'list', ['a'], { guess: 1 });
    expect(Object.keys(plain.row('a') ?? {})).not.toContain('aria-selected');
    expect(plain.attributes()).toEqual({ id: 'p', role: 'list', 'aria-orientation': undefined });
    const pointed = new List('p', 'listbox', ['a'], { guess: 1, focus: 'pointed' });
    expect(pointed.holder()).toEqual({ 'aria-controls': 'p', 'aria-activedescendant': undefined });
    expect(pointed.go('a')).toEqual({ key: 'a', id: 'p-a', focus: false });
    expect(pointed.holder()['aria-activedescendant']).toBe('p-a');
    expect(pointed.row('a')?.['tabindex']).toBeUndefined();
    expect(pointed.draw({ top: 5, height: 1 }).kept).toBeUndefined();
    // What names it finds it in the page, wherever the list is scrolled to.
    pointed.change(['a', 'b'], 0);
    expect(pointed.draw({ top: 5, height: 1 }).kept).toBe(0);
});

test('two keys never share an id', () => {
    expect(['row-1', 'a b', 'a_20_b', '😀', ''].map((key) => id('l', key))).toEqual([
        'l-row-1',
        'l-a_20_b',
        'l-a_5f_20_5f_b',
        'l-_1f600_',
        'l-',
    ]);
});

test('the focus goes to the first place that is there', () => {
    const plan = { wanted: ['opener', 'toolbar'], last: 'main' };
    const to = (...there: readonly string[]): unknown => settle(plan, (one) => there.includes(one));
    expect(to('main', 'toolbar', 'opener')).toBe('opener');
    expect(to('main', 'toolbar')).toBe('toolbar');
    expect([to('main'), to()]).toEqual(['main', undefined]);
});

test('a dialog, a field, a notice and a text say what they are', () => {
    const back = { wanted: [], last: 'main' };
    expect(dialogAttributes({ id: 'd', name: { by: 'title' }, back })).toEqual({
        id: 'd',
        role: undefined,
        'aria-labelledby': 'title',
        'aria-label': undefined,
        'aria-describedby': undefined,
    });
    const urgent = { id: 'd', name: { text: 'Delete?' }, help: 'why', urgent: true, back };
    expect(dialogAttributes(urgent)).toEqual({
        id: 'd',
        role: 'alertdialog',
        'aria-labelledby': undefined,
        'aria-label': 'Delete?',
        'aria-describedby': 'why',
    });
    expect(fieldAttributes({ id: 'n' }).control).toEqual({
        id: 'n',
        'aria-describedby': undefined,
        'aria-invalid': 'false',
        required: undefined,
    });
    expect(fieldAttributes({ id: 'n', helped: true, wrong: true, required: true })).toEqual({
        control: {
            id: 'n',
            'aria-describedby': 'n-error n-help',
            'aria-invalid': 'true',
            required: '',
        },
        label: { for: 'n' },
        help: { id: 'n-help' },
        error: { id: 'n-error' },
    });
    expect(region('assertive')['role']).toBe('alert');
    expect(region('polite')).toEqual({
        role: 'status',
        'aria-live': 'polite',
        'aria-atomic': 'true',
    });
    const notices = new Notices();
    const said = ['Saved', 'Saved', 'Saved', 'Sent'].map((text) => notices.say(text));
    expect(said).toEqual(['Saved', 'Saved\u00a0', 'Saved', 'Sent']);
    // The region is empty from the start, so nothing is no change there.
    expect(new Notices().say('')).toBe('\u00a0');
    expect(written()).toEqual({ lang: '', dir: 'auto' });
    expect(written({ language: 'ar', direction: 'rtl' })).toEqual({ lang: 'ar', dir: 'rtl' });
});

test('tabs go round and show one panel', () => {
    const tabs = new Tabs('t', ['a', 'b', 'c'], 'automatic', 'horizontal', 'ltr');
    const shown = (...keys: readonly (typeof KEYS)[number][]): (string | undefined)[] =>
        keys.map((key) => tabs.press(key)?.shown);
    expect(shown('ArrowLeft', 'ArrowRight', 'ArrowRight')).toEqual(['c', 'a', 'b']);
    expect(shown('End', 'Home')).toEqual(['c', 'a']);
    expect(shown('ArrowDown', 'PageUp', 'PageDown')).toEqual([undefined, undefined, undefined]);
    expect([tabs.go('b'), tabs.go('x')]).toEqual([{ focus: 't-b', shown: 'b' }, undefined]);
    expect(tabs.attributes()).toEqual({
        id: 't',
        role: 'tablist',
        'aria-orientation': 'horizontal',
    });
    const made =
        (...keys: readonly string[]) =>
        (): unknown =>
            new Tabs('t', keys, 'manual', 'vertical', 'ltr');
    expect(refused(made())).toEqual(['empty', undefined]);
    expect(refused(made('a', 'b', 'b'))).toEqual(['twice', 2]);
});

test('a tab that waits shows its panel when it is pressed', () => {
    const tabs = new Tabs('t', ['a', 'b'], 'manual', 'vertical', 'ltr');
    expect(tabs.press('ArrowDown')).toEqual({ focus: 't-b', shown: 'a' });
    expect(tabs.tab('b')).toEqual({
        id: 't-b',
        role: 'tab',
        'aria-selected': 'false',
        'aria-controls': 't-b_panel',
        tabindex: '0',
    });
    expect(tabs.tab('a')?.['tabindex']).toBe('-1');
    tabs.left();
    expect(tabs.tab('a')?.['tabindex']).toBe('0');
    tabs.press('ArrowDown');
    expect(tabs.press(shifted('Enter'))).toBeUndefined();
    expect(tabs.press({ key: 'Enter', shift: false })).toEqual({ focus: 't-b', shown: 'b' });
    tabs.press('ArrowDown');
    expect([tabs.press(' ')?.shown, tabs.shown]).toEqual(['a', 'a']);
    expect(tabs.panel('a', false)).toEqual({
        id: 't-a_panel',
        role: 'tabpanel',
        'aria-labelledby': 't-a',
        tabindex: '0',
        hidden: undefined,
    });
    const hidden = tabs.panel('b', true);
    expect([hidden?.['tabindex'], hidden?.['hidden']]).toEqual([undefined, '']);
    expect([tabs.tab('x'), tabs.panel('x', true)]).toEqual([undefined, undefined]);
});

test('a text is asked about once, and an older answer passed over', () => {
    const asking = new Asking<string>(300);
    expect([asking.state, asking.dueMs, asking.good]).toEqual(['idle', undefined, undefined]);
    expect(asking.tick(1_000)).toEqual({});
    expect(asking.typed('', 1_000)).toEqual({});
    expect(asking.dueMs).toBe(1_300);
    asking.typed('a', 1_100);
    asking.typed('a', 1_200);
    expect([asking.state, asking.dueMs, asking.tick(1_399)]).toEqual(['waiting', 1_400, {}]);
    expect(asking.tick(1_400)).toEqual({ asks: { number: 1, text: 'a' }, says: 'checking' });
    expect(asking.tick(1_500)).toEqual({});
    expect(asking.typed('ab', 1_600)).toEqual({ drops: 1 });
    expect([asking.answered(1, 'late'), asking.failed(1), asking.good]).toEqual([
        {},
        {},
        undefined,
    ]);
    // It is being checked still, which was said.
    expect(asking.tick(1_900)).toEqual({ asks: { number: 2, text: 'ab' } });
    expect(asking.answered(2, 'good')).toEqual({ says: 'checked' });
    expect([asking.state, asking.good]).toEqual(['checked', { text: 'ab', answer: 'good' }]);
    expect(asking.answered(2, 'again')).toEqual({});
    expect(asking.again(2_000)).toEqual({ asks: { number: 3, text: 'ab' }, says: 'checking' });
    expect(asking.again(2_100)).toEqual({ drops: 3, asks: { number: 4, text: 'ab' } });
    expect(asking.failed(4)).toEqual({ says: 'failed' });
    expect([asking.state, asking.good?.answer, asking.failed(4)]).toEqual(['failed', 'good', {}]);
    asking.again(2_200);
    asking.typed('abc', 2_300);
    expect(asking.clear()).toEqual({});
    expect([asking.state, asking.dueMs, asking.good]).toEqual(['idle', undefined, undefined]);
    expect(asking.again(2_400)).toEqual({ asks: { number: 6, text: '' }, says: 'checking' });
    expect(asking.clear()).toEqual({ drops: 6 });
    asking.typed('d', 2_500);
    expect(asking.tick(2_800)).toEqual({ asks: { number: 7, text: 'd' }, says: 'checking' });
});

test('a question nothing was typed for is about the empty text', () => {
    const asking = new Asking<string>(300);
    expect(asking.again(0).asks).toEqual({ number: 1, text: '' });
});

test('a person is asked once and goes the way they were going', () => {
    const leaving = new Leaving();
    expect(WAYS.map((way) => leaving.leave(way).name)).toEqual(['go', 'go', 'go']);
    leaving.changed('title');
    leaving.changed('body');
    leaving.saved('title');
    expect(leaving.isUnsaved).toBe(true);
    const stay = (back: boolean, ask: boolean): unknown => ({ name: 'stay', back, ask });
    expect(leaving.leave('link')).toEqual(stay(false, true));
    expect(leaving.leave('back')).toEqual(stay(true, false));
    expect(leaving.leave('close')).toEqual({ name: 'browser' });
    expect([leaving.answered(false), leaving.isUnsaved]).toEqual([undefined, true]);
    expect(leaving.leave('back')).toEqual(stay(true, true));
    expect([leaving.answered(true), leaving.isUnsaved]).toEqual(['back', false]);
    leaving.changed('body');
    expect([leaving.answered(true), leaving.isUnsaved]).toEqual([undefined, true]);
});
