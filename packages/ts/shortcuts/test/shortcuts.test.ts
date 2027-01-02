import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { KINDS, says } from '../src/error.ts';
import { CHOOSING, NO_TEXT } from '../src/field.ts';
import {
    type Answer,
    INPUTS,
    type Input,
    KEEPERS,
    Keys,
    MODIFIERS,
    MOST_SHORTCUTS,
    MOST_STROKES,
    type Modifier,
    PLATFORMS,
    type Platform,
    type Press,
    type Scope,
    type Shortcut,
    ShortcutError,
    Shortcuts,
    Stroke,
    TYPINGS,
    WAYS,
    english,
    inputOf,
    keeper,
    platformOf,
    written,
} from '../src/index.ts';
import { CLOSING, FINDING, FUNCTIONS, MOVING } from '../src/kept.ts';
import { APPLE } from '../src/platform.ts';
import { COMPOSING, COMPOSING_CODE, HELD, isPress } from '../src/press.ts';
import { BESIDE, PLACES, UNUSABLE } from '../src/stroke.ts';
import { ORDER, WORDS } from '../src/written.ts';

/** The kind, the place and the other place `made` is refused by, or nothing where it is not. */
function refused(made: () => unknown): unknown[] | undefined {
    try {
        made();
        return undefined;
    } catch (error) {
        if (error instanceof ShortcutError) {
            return [error.kind, error.at, error.with];
        }
        throw error;
    }
}

const SCOPES: readonly Scope<string>[] = [
    { name: 'page', alone: false },
    { name: 'panel', alone: false },
    { name: 'dialog', alone: true },
];

type Given = Partial<Omit<Shortcut<string, string>, 'keys'>>;

/** A shortcut of the page that does its first keys. */
function on(keys: string | readonly string[], more: Given = {}): Shortcut<string, string> {
    const every = typeof keys === 'string' ? [keys] : keys;
    const does = String(every[0]);
    const read = every.map((one) => Keys.read(one));
    return { does, label: does, scope: 'page', keys: read, ...more };
}

function list(
    platform: Platform,
    ...shortcuts: readonly Shortcut<string, string>[]
): Shortcuts<string, string> {
    return new Shortcuts(platform, 1_000, SCOPES, shortcuts);
}

/** A press of `key`, whose place is named as a letter's is where it is one. */
function press(key: string, more: Partial<Press> = {}): Press {
    return { key, code: key.length === 1 ? `Key${key.toUpperCase()}` : key, ...more };
}

function act(does: string): Answer<string> {
    return { name: 'act', does };
}
const [passed, kept, begun] = (['passed', 'kept', 'begun'] as const).map((name) => ({ name }));
const control: readonly Modifier[] = ['Control'];
const spared: Given = { character: 'setting' };
const over: Given = { takesOver: true };

test('each table is the crate’s', () => {
    expect({
        APPLE,
        BESIDE: [...BESIDE],
        CHOOSING,
        CLOSING,
        COMPOSING,
        COMPOSING_CODE,
        FINDING,
        FUNCTIONS,
        HELD,
        INPUTS,
        KEEPERS,
        KINDS: KINDS.map((kind) => [kind, says(kind)]),
        MODIFIERS,
        MOST_SHORTCUTS,
        MOST_STROKES,
        MOVING,
        NO_TEXT,
        ORDER,
        PLACES: [...PLACES],
        PLATFORMS,
        TYPINGS,
        UNUSABLE,
        WAYS,
        WORDS,
    }).toEqual(tables('shortcuts'));
});

test('a refusal says which shortcut and which other', () => {
    const none = new ShortcutError('empty');
    expect([none.name, none.message]).toEqual(['ShortcutError', 'it has no keys']);
    expect(new ShortcutError('system', 1).message).toBe(
        'shortcut 1: the system or the browser keeps its keys for itself',
    );
    expect(new ShortcutError('clash', 2, 0).message).toBe(
        "shortcut 2: its keys clash with another's in its scope, at 0",
    );
});

test('a stroke is read and written the same', () => {
    for (const text of [
        's',
        'Shift+s',
        'Primary+Control+Alt+Shift+Meta+Enter',
        'Control+Plus',
        'Alt+at:KeyB',
        'Shift+at:Slash',
        '?',
        'Shift+Space',
        'F13',
        'é',
        'g i Enter',
        'a b c d',
    ]) {
        expect(Keys.read(text).toString()).toBe(text);
    }
    expect(Stroke.read('S').toString()).toBe('s');
    // The key is the sign a press of it names, and `Plus` how it is written.
    expect(Stroke.read('Control+Plus').key).toEqual({ written: '+' });
    // Two characters in lower case, and one key.
    expect(Stroke.read('Shift+İ').toString()).toBe('Shift+i');
    expect(new Stroke(['Shift', 'Primary'], { written: 'K' }).toString()).toBe('Primary+Shift+k');
});

test.each([
    ['', 'empty'],
    ['a  b', 'key'],
    ['a b c d e', 'long'],
    ['+', 'modifier'],
    ['Ctrl+s', 'modifier'],
    ['Shift+Shift+s', 'modifier'],
    ['Shift+', 'key'],
    ['Shift', 'key'],
    ['enter', 'key'],
    ['aEnter', 'key'],
    ['Page-Up', 'key'],
    ['\u0007', 'key'],
    ['\u0085', 'key'],
    ['at:', 'key'],
    ['at:K', 'key'],
    ['at:keyK', 'key'],
    ['at:ShiftLeft', 'key'],
    ['Shift+?', 'shifted'],
    ['Shift+1', 'shifted'],
])('the keys %j are refused as %s', (text, kind) => {
    expect(refused(() => Keys.read(text))).toEqual([kind, undefined, undefined]);
});

test('a space is no key, and is named', () => {
    expect(refused(() => new Stroke([], { written: ' ' }))?.[0]).toBe('key');
    expect(isPress({ key: ' ', code: 'Space' }, Stroke.read('Space'), 'other')).toBe(true);
});

test.each([
    ['KeyK', 'k'],
    ['Digit7', '7'],
    ['Slash', '/'],
    ['NumpadEnter', 'Enter'],
    ['Numpad7', '7'],
    ['NumpadAdd', '+'],
    ['IntlBackslash', '\\'],
    ['NumpadClear', 'NumpadClear'],
    ['KeyKK', 'KeyKK'],
    ['AKeyK', 'AKeyK'],
    ['ArrowUp', 'ArrowUp'],
])('the place %s usually writes %s', (placed, usual) => {
    expect(new Stroke([], { placed }).usual()).toBe(usual);
});

test('a platform is found by its name and has its own modifier', () => {
    const names = ['MacIntel', 'macOS', 'iPhone', 'iPad', 'iPod', 'iOS', 'Windows', '', 'a Mac'];
    expect(names.map(platformOf)).toEqual([
        ...['apple', 'apple', 'apple', 'apple', 'apple', 'apple'],
        ...['other', 'other', 'other'],
    ]);
    const primary = Stroke.read('Primary+k');
    expect([primary.held('apple'), primary.held('other')]).toEqual([['Meta'], ['Control']]);
    expect(Stroke.read('Control+Primary+k').held('apple')).toEqual(['Control', 'Meta']);
});

const [s, r, b, none] = ['system', 'assistive', 'browser', undefined];
test.each<[string, string | undefined, string | undefined]>([
    ['Tab', s, s],
    ['Shift+Tab', s, s],
    ['Primary+Space', s, s],
    ['Control+Escape', s, s],
    ['Escape', none, none],
    ['Shift+Escape', none, none],
    ['Shift+Space', b, b],
    ['Meta+k', b, s],
    ['Alt+F4', b, s],
    ['Control+F4', b, b],
    ['F5', b, b],
    ['F13', none, none],
    ['Primary+w', s, s],
    ['Primary+Shift+n', s, s],
    ['Control+w', b, s],
    ['Alt+w', b, b],
    ['w', none, none],
    ['Insert', r, r],
    ['Control+Alt+k', r, b],
    ['Alt+k', b, b],
    ['Control+k', b, b],
    ['Shift+k', none, none],
    ['Alt+ArrowLeft', b, b],
    ['Delete', none, none],
    ['Primary+Delete', none, none],
    ['/', b, b],
    ["'", b, b],
    ['at:NumpadDivide', b, b],
    ['at:Numpad0', none, none],
    ['?', none, none],
])('who keeps %s', (text, apple, other) => {
    const stroke = Stroke.read(text);
    expect([keeper(stroke, 'apple'), keeper(stroke, 'other')]).toEqual([apple, other]);
});

test.each<[string, Platform, Press, boolean]>([
    ['k', 'other', press('k'), true],
    ['k', 'other', press('K'), true],
    ['Shift+k', 'other', press('k'), false],
    ['j', 'other', press('k'), false],
    ['Shift+k', 'other', press('K', { held: ['Shift'] }), true],
    ['k', 'other', press('K', { held: ['Shift'] }), false],
    ['Primary+k', 'apple', press('k', { held: ['Meta'] }), true],
    ['Primary+k', 'other', press('k', { held: ['Meta'] }), false],
    ['Primary+k', 'other', press('k', { held: control }), true],
    ['Control+Shift+k', 'other', press('K', { held: ['Shift', 'Control'] }), true],
    ['at:KeyK', 'other', { key: 'л', code: 'KeyK' }, true],
    ['k', 'other', { key: 'л', code: 'KeyK' }, false],
    ['at:KeyK', 'other', { key: 'k', code: 'KeyL' }, false],
    ['at:KeyK', 'other', press('k', { held: ['Alt'] }), false],
    ['at:KeyE', 'other', { key: '€', code: 'KeyE', altGraph: true }, false],
    [
        'Control+Alt+at:KeyE',
        'other',
        { key: '€', code: 'KeyE', held: ['Control', 'Alt'], altGraph: true },
        false,
    ],
    ['Control+Alt+at:KeyE', 'other', press('e', { held: ['Control', 'Alt'] }), true],
    ['Alt+at:KeyA', 'apple', { key: 'å', code: 'KeyA', held: ['Alt'], altGraph: true }, true],
    ['Shift+i', 'other', { key: 'İ', code: 'Quote', held: ['Shift'] }, true],
    ['?', 'other', press('?', { held: ['Shift'] }), true],
    ['?', 'other', press('?'), true],
    ['?', 'other', press('?', { held: ['Shift', 'Control'] }), false],
    ['Primary+?', 'other', press('?', { held: ['Shift', 'Control'] }), true],
    ['@', 'apple', press('@', { held: ['Alt'] }), true],
    ['@', 'other', press('@', { held: ['Alt'] }), false],
    ['Alt+@', 'apple', press('@', { held: ['Alt'] }), true],
    ['Alt+@', 'apple', press('@'), false],
    ['@', 'apple', press('@', { held: ['Alt'], altGraph: true }), true],
    ['@', 'apple', press('@', { held: ['Control', 'Alt'], altGraph: true }), false],
    ['@', 'other', press('@', { held: ['Control', 'Alt'], altGraph: true }), true],
    ['@', 'other', press('@', { held: ['Control', 'Alt'] }), false],
    ['@', 'other', press('@', { held: ['Control', 'Alt', 'Meta'], altGraph: true }), false],
    ['k', 'other', press('k', { held: ['Control', 'Alt'], altGraph: true }), false],
])('%s on %s and the press %j', (text, platform, pressed, is) => {
    expect(isPress(pressed, Stroke.read(text), platform)).toBe(is);
});

test.each<[string, readonly Shortcut<string, string>[], unknown[] | undefined]>([
    ['a scope there is not', [on('Delete', { scope: 'nowhere' })], ['scope', 0, undefined]],
    ['the same twice', [on('Delete'), on('F13'), on('Delete')], ['twice', 2, 0]],
    ['no keys', [on([])], ['empty', 0, undefined]],
    ['the system’s', [on('Primary+w', over)], ['system', 0, undefined]],
    ['a screen reader’s', [on('Control+Alt+k', over)], ['assistive', 0, undefined]],
    ['a browser’s', [on('F13'), on('Primary+s')], ['browser', 1, undefined]],
    ['a browser’s, said', [on('Primary+s', over)], undefined],
    ['a second way', [on(['Delete', 'F13 Tab'])], ['system', 0, undefined]],
    ['a letter', [on('k')], ['character', 0, undefined]],
    ['a capital', [on('Shift+k')], ['character', 0, undefined]],
    ['a place that writes one', [on('at:KeyK')], ['character', 0, undefined]],
    ['a sequence of letters', [on('g i')], ['character', 0, undefined]],
    ['a letter as a second way', [on(['Delete', 'k'])], ['character', 0, undefined]],
    ['the space bar', [on('Space', over)], ['character', 0, undefined]],
    ['a letter above', [on('k', { scope: 'panel' })], ['character', 0, undefined]],
    ['a letter, by a setting', [on('k', spared)], undefined],
    ['a letter, by focus', [on('k', { scope: 'panel', character: 'focus' })], undefined],
    ['a letter, by focus below', [on('k', { character: 'focus' })], ['character', 0, undefined]],
    ['a letter after a modifier', [on('Primary+k s', over)], undefined],
    ['a clash', [on('Delete'), on('F13'), on(['F14', 'Delete'])], ['clash', 2, 0]],
    ['a clash elsewhere', [on('F14'), on(['F13', 'F14'], { scope: 'panel' })], undefined],
])('a list with %s', (_, shortcuts, error) => {
    expect(refused(() => list('other', ...shortcuts))).toEqual(error);
});

test('a scope is listed once', () => {
    const twice = [...SCOPES, { name: 'page', alone: true }];
    const made = (): unknown => new Shortcuts('other', 1, twice, []);
    expect(refused(made)).toEqual(['scope', undefined, undefined]);
    expect(refused(() => new Shortcuts('other', 1, [], [on('F13')]))?.[0]).toBe('scope');
});

test('a list holds a thousand and no more', () => {
    const many = (count: number) => (): unknown => {
        const names = Array.from({ length: count }, (_, at) => `F${at + 13}`);
        return list('other', ...names.map((name) => on(name)));
    };
    expect(refused(many(MOST_SHORTCUTS))).toBeUndefined();
    expect(refused(many(MOST_SHORTCUTS + 1))).toEqual(['many', undefined, undefined]);
});

test.each([
    ['k', 'k', true],
    ['g', 'g i', true],
    ['g i', 'g', true],
    ['k', 'at:KeyK', true],
    ['Primary+k', 'Control+k', true],
    ['Primary+k', 'Meta+k', true],
    ['k', 'j', false],
    ['k', 'Shift+k', false],
    ['g i', 'g h', false],
    ['Control+k', 'Meta+k', false],
])('whether %s and %s clash', (ours, theirs, clash) => {
    expect(Keys.read(ours).clashes(Keys.read(theirs))).toBe(clash);
});

test('a sequence is waited for and then forgotten', () => {
    const all = list('other', on('g i', spared), on('i', spared));
    expect(all.press(press('g'), 5_000)).toEqual(begun);
    expect(all.press(press('i'), 6_000)).toEqual(act('g i'));
    expect(all.press(press('i'), 6_001)).toEqual(act('i'));
    expect(all.press(press('g'), 7_000)).toEqual(begun);
    expect(all.press(press('i'), 8_001)).toEqual(act('i'));
    // Shift alone and the first key held down end nothing.
    expect(all.press(press('g'), 9_000)).toEqual(begun);
    expect(all.press(press('Shift'), 9_001)).toEqual(passed);
    expect(all.press(press('g', { repeated: true }), 9_002)).toEqual(kept);
    expect(all.press(press('i'), 9_003)).toEqual(act('g i'));
    // What does not go on with it ends it, and is a press of its own.
    expect(all.press(press('g'), 9_100)).toEqual(begun);
    expect(all.press(press('x'), 9_101)).toEqual(passed);
    expect(all.press(press('i'), 9_102)).toEqual(act('i'));
    expect(all.press(press('g'), 9_200)).toEqual(begun);
    expect(all.press(press('g'), 9_201)).toEqual(begun);
    expect(all.press(press('i'), 9_202)).toEqual(act('g i'));
});

test('a key held down acts again only where it is said to', () => {
    const all = list('other', on('F13'), on('F14', { repeats: true }), on('F15 F16'));
    const held = (key: string): Press => press(key, { repeated: true });
    expect(all.press(press('F13'), 0)).toEqual(act('F13'));
    expect(all.press(held('F13'), 1)).toEqual(kept);
    expect(all.press(held('F14'), 2)).toEqual(act('F14'));
    expect(all.press(held('F15'), 3)).toEqual(kept);
    expect(all.press(press('F16'), 4)).toEqual(passed);
});

test('nothing acts while an input method composes', () => {
    const all = list(
        'other',
        on('Escape', { typing: 'always' }),
        on('F13 F14'),
        on('F14'),
        on('Alt+at:KeyB', over),
    );
    const escape = press('Escape', { typing: 'text' });
    expect(all.press({ ...escape, keyCode: 27, composing: false }, 0)).toEqual(act('Escape'));
    expect(all.press({ ...escape, composing: true }, 1)).toEqual(passed);
    expect(all.press({ ...escape, keyCode: 229 }, 2)).toEqual(passed);
    expect(all.press({ key: 'Process', code: 'Escape' }, 3)).toEqual(passed);
    expect(all.press(press('F13'), 4)).toEqual(begun);
    expect(all.press({ ...escape, composing: true }, 5)).toEqual(passed);
    expect(all.press(press('F14'), 6)).toEqual(act('F14'));
    // Nor does a key known by its place, which a composition does not change.
    const placed: Press = { key: 'b', code: 'KeyB', held: ['Alt'] };
    expect(all.press(placed, 7)).toEqual(act('Alt+at:KeyB'));
    expect(all.press({ ...placed, key: 'Process' }, 8)).toEqual(passed);
});

test('a text that is typed is left alone', () => {
    const every = [
        on('k', spared),
        on('Primary+k s', over),
        on('Alt+at:KeyB', over),
        on('Primary+z', { ...over, typing: 'never' }),
        on('Escape', { typing: 'always' }),
        on('F13'),
    ];
    const other = list('other', ...every);
    const field = (key: string, held: readonly Modifier[] = []): Press =>
        press(key, { held, typing: 'text' });
    expect(other.press(press('k'), 0)).toEqual(act('k'));
    expect(other.press(field('k'), 1)).toEqual(passed);
    expect(other.press(field('k', control), 2)).toEqual(begun);
    expect(other.press(field('s'), 3)).toEqual(act('Primary+k s'));
    expect(other.press(field('z', control), 4)).toEqual(passed);
    expect(other.press(press('z', { held: control }), 5)).toEqual(act('Primary+z'));
    expect(other.press(field('Escape'), 6)).toEqual(act('Escape'));
    expect(other.press(field('F13'), 7)).toEqual(passed);
    expect(other.press(field('b', ['Alt']), 8)).toEqual(act('Alt+at:KeyB'));
    const apple = list('apple', ...every);
    expect(apple.press(field('b', ['Alt']), 0)).toEqual(passed);
    expect(apple.press(press('b', { held: ['Alt'] }), 1)).toEqual(act('Alt+at:KeyB'));
    // With a key that writes nothing Option is a modifier as Alt is.
    const option = list(
        'apple',
        on('Alt+ArrowDown', over),
        on('Alt+Enter', over),
        on('Alt+at:Digit7', over),
        on('Alt+F13', over),
    );
    expect(option.press(field('ArrowDown', ['Alt']), 0)).toEqual(act('Alt+ArrowDown'));
    expect(option.press(field('F13', ['Alt']), 1)).toEqual(act('Alt+F13'));
    expect(option.press(field('Enter', ['Alt']), 2)).toEqual(passed);
    expect(option.press({ ...field('¶', ['Alt']), code: 'Digit7' }, 3)).toEqual(passed);
    // Shift with a letter writes one everywhere.
    const capital = list('other', on('Shift+j', spared));
    expect(capital.press(field('J', ['Shift']), 0)).toEqual(passed);
});

test('a select keeps the keys it is gone through by', () => {
    const all = list(
        'other',
        on('Alt+ArrowDown', over),
        on('Alt+PageUp', { ...over, typing: 'always' }),
        on('Alt+Home', { ...over, typing: 'never' }),
        on('Primary+Enter', over),
        on('k', spared),
    );
    const pressed = (key: string, held: readonly Modifier[], typing?: Input): unknown =>
        all.press(press(key, { held, typing }), 0);
    expect(pressed('ArrowDown', ['Alt'])).toEqual(act('Alt+ArrowDown'));
    expect(pressed('ArrowDown', ['Alt'], 'text')).toEqual(act('Alt+ArrowDown'));
    expect(pressed('ArrowDown', ['Alt'], 'select')).toEqual(passed);
    // One that says it always holds takes them.
    expect(pressed('PageUp', ['Alt'], 'select')).toEqual(act('Alt+PageUp'));
    expect(pressed('Home', ['Alt'], 'select')).toEqual(passed);
    expect(pressed('Home', ['Alt'])).toEqual(act('Alt+Home'));
    // What it has no use for is a shortcut's as in a text.
    expect(pressed('Enter', control, 'select')).toEqual(act('Primary+Enter'));
    expect(pressed('k', [], 'select')).toEqual(passed);
});

test('what is declined is the browser’s while the key is down', () => {
    const all = list('other', on('F13'), on('F14', { repeats: true }), on('F15 F16'));
    const held = (key: string): Press => press(key, { repeated: true });
    expect(all.press(press('F13'), 0)).toEqual(act('F13'));
    all.decline();
    expect([all.press(held('F13'), 1), all.press(held('F13'), 2)]).toEqual([passed, passed]);
    // A key that was down before the list was there was not declined.
    expect(list('other', on('F13')).press(held('F13'), 0)).toEqual(kept);
    // Pressed anew it is asked about anew.
    expect(all.press(press('F13'), 3)).toEqual(act('F13'));
    expect(all.press(held('F13'), 4)).toEqual(kept);
    // One that repeats is asked about each time.
    expect(all.press(press('F14'), 5)).toEqual(act('F14'));
    all.decline();
    expect(all.press(held('F14'), 6)).toEqual(act('F14'));
    expect(all.press(press('F15'), 7)).toEqual(begun);
    expect(all.press(held('F15'), 8)).toEqual(kept);
});

test('a scope covers those below it', () => {
    const all = list(
        'other',
        on('F13'),
        on('F14'),
        on('F13 F15', { scope: 'panel' }),
        on('F16', { scope: 'dialog' }),
    );
    expect(all.press(press('F13'), 0)).toEqual(act('F13'));
    expect(all.press(press('F16'), 1)).toEqual(passed);
    expect([all.open('panel'), all.open('nowhere')]).toEqual([true, false]);
    expect(all.press(press('F13'), 2)).toEqual(begun);
    expect(all.press(press('F15'), 3)).toEqual(act('F13 F15'));
    expect(all.press(press('F14'), 4)).toEqual(act('F14'));
    expect(all.open('dialog')).toBe(true);
    expect(all.press(press('F16'), 5)).toEqual(act('F16'));
    expect(all.press(press('F14'), 6)).toEqual(passed);
    expect([all.close('panel'), all.open('panel')]).toEqual([true, true]);
    expect(all.press(press('F13'), 7)).toEqual(begun);
    expect([all.close('panel'), all.close('panel')]).toEqual([true, false]);
    expect(all.press(press('F15'), 8)).toEqual(passed);
    expect(all.close('dialog')).toBe(true);
    expect(all.press(press('F14'), 9)).toEqual(act('F14'));
    expect([all.close('page'), all.close('nowhere')]).toEqual([false, false]);
    expect(all.press(press('F14'), 10)).toEqual(act('F14'));
});

test('a scope is open until the last that holds it lets go', () => {
    const all = list('other', on('F13'), on('F14 F15', { scope: 'panel' }));
    expect(all.open('panel')).toBe(true);
    expect(all.press(press('F14'), 0)).toEqual(begun);
    // One more that holds it changes nothing, and ends no sequence. Neither does the first of them
    // that lets go.
    expect(all.open('panel')).toBe(false);
    expect(all.press(press('F15'), 1)).toEqual(act('F14 F15'));
    expect(all.press(press('F14'), 2)).toEqual(begun);
    expect(all.close('panel')).toBe(false);
    expect(all.press(press('F15'), 3)).toEqual(act('F14 F15'));
    expect(all.close('panel')).toBe(true);
    expect(all.press(press('F14'), 4)).toEqual(passed);
    // Nobody who lets go of nothing is counted.
    expect([all.close('panel'), all.open('panel')]).toEqual([false, true]);
    expect(all.press(press('F14'), 5)).toEqual(begun);
});

test('a scope that is held in a dialog too is left below it', () => {
    const all = list('other', on('F13'), on('F14', { scope: 'panel' }));
    expect([all.open('panel'), all.open('dialog')]).toEqual([true, true]);
    expect(all.press(press('F14'), 0)).toEqual(passed);
    expect(all.open('panel')).toBe(true);
    expect(all.press(press('F14'), 1)).toEqual(act('F14'));
    expect(all.press(press('F13'), 2)).toEqual(passed);
    // The page is what opens no scope over a dialog.
    expect(all.open('page')).toBe(false);
    expect(all.press(press('F13'), 3)).toEqual(passed);
    expect(all.close('panel')).toBe(true);
    expect(all.press(press('F14'), 4)).toEqual(passed);
    expect(all.close('dialog')).toBe(true);
    expect(all.press(press('F14'), 5)).toEqual(act('F14'));
    expect(all.close('panel')).toBe(true);
    expect(all.press(press('F14'), 6)).toEqual(passed);
});

test('opening, closing and turning forget what was begun', () => {
    const all = list('other', on('F13 F14'), on('F15'));
    const changes: readonly (() => boolean)[] = [
        () => all.open('panel'),
        () => all.close('panel'),
        () => all.turn('F15', true),
        () => all.remap('F15', [Keys.read('F16')]),
    ];
    for (const [at, change] of changes.entries()) {
        expect(all.press(press('F13'), at)).toEqual(begun);
        expect(change()).toBe(true);
        expect(all.press(press('F14'), at)).toEqual(passed);
    }
});

test('a person turns a shortcut off and gives it other keys', () => {
    const all = list('other', on('k', spared), on('Delete'), on('Escape'));
    expect([all.turn('k', false), all.turn('nothing', true)]).toEqual([true, false]);
    expect(all.press(press('k'), 0)).toEqual(passed);
    expect(all.help('other', english).map((one) => one.on)).toEqual([false, true, true]);
    expect(all.turn('k', true)).toBe(true);
    const chosen = [Keys.read('Primary+j')];
    expect([all.remap('k', chosen), all.remap('nothing', chosen)]).toEqual([true, false]);
    expect(all.press(press('j', { held: control }), 1)).toEqual(act('k'));
    expect(all.press(press('k'), 2)).toEqual(passed);
    expect([all.keys('k')?.join(), all.keys('nothing')]).toEqual(['Primary+j', undefined]);
    const remapped = (does: string, ...keys: readonly string[]): unknown =>
        refused(() =>
            all.remap(
                does,
                keys.map((one) => Keys.read(one)),
            ),
        );
    expect(remapped('k')).toEqual(['empty', 0, undefined]);
    expect(remapped('k', 'Delete')).toEqual(['clash', 0, 1]);
    expect(remapped('Delete', 'd')).toEqual(['character', 1, undefined]);
    expect(remapped('k', 'Tab')).toEqual(['system', 0, undefined]);
    expect(all.press(press('j', { held: control }), 3)).toEqual(act('k'));
    // Its own keys back, unless another has them by then.
    expect(all.restore('k')).toBe(true);
    expect(all.press(press('k'), 4)).toEqual(act('k'));
    expect(remapped('Escape', 'F13')).toBeUndefined();
    // It clashes with no key of its own.
    expect(remapped('Escape', 'F13', 'F14')).toBeUndefined();
    expect(remapped('Delete', 'Escape')).toBeUndefined();
    expect(refused(() => all.restore('Escape'))).toEqual(['clash', 2, 1]);
    expect(all.restore('nothing')).toBe(false);
});

test.each<[string, Platform, string, string, string | undefined]>([
    ['Primary+Shift+k', 'apple', '⇧⌘K', 'Shift Command K', 'Shift+Meta+K'],
    ['Primary+Shift+k', 'other', 'Ctrl+Shift+K', 'Control Shift K', 'Control+Shift+K'],
    ['Control+Alt+ArrowUp', 'apple', '⌃⌥↑', 'Control Option Up Arrow', 'Control+Alt+ArrowUp'],
    ['Alt+at:KeyB', 'other', 'Alt+B', 'Alt B', 'Alt+B'],
    ['at:Slash', 'other', '/', 'Slash', '/'],
    ['g i', 'other', 'G I', 'G then I', undefined],
    ['?', 'other', '?', 'Question Mark', undefined],
    ['Primary+7', 'other', 'Ctrl+7', 'Control 7', 'Control+7'],
    ['Primary+,', 'apple', '⌘,', 'Command Comma', 'Meta+,'],
    ['Delete', 'other', 'Del', 'Delete', 'Delete'],
    ['F13', 'apple', 'F13', 'F13', 'F13'],
    ['Shift+ß', 'other', 'Shift+ß', 'Shift ß', 'Shift+ß'],
])('%s is written on %s', (text, platform, shown, spoken, aria) => {
    expect(written(Keys.read(text), platform, english)).toEqual({ shown, spoken, aria });
});

test('the help is the whole list in the words it is handed', () => {
    const away: Given = { does: 'away', label: 'Sluiten', scope: 'dialog' };
    const all = list('other', on(['Delete', 'F13 F14']), on('Escape', away));
    const [first, second] = all.help('other', (name) => `<${name}>`);
    expect(first?.keys.map((keys) => keys.spoken)).toEqual(['<Delete>', '<F13> <then> <F14>']);
    expect(second).toEqual({
        ...away,
        on: true,
        keys: [{ shown: 'Esc', spoken: '<Escape>', aria: 'Escape' }],
    });
});

test.each([
    ['input', 'text', false, 'text'],
    ['INPUT', 'search', false, 'text'],
    ['input', 'checkbox', false, undefined],
    ['input', 'SUBMIT', false, undefined],
    ['input', 'chec\u{212A}box', false, 'text'],
    ['textarea', '', false, 'text'],
    ['SELECT', '', false, 'select'],
    ['select', '', true, 'select'],
    ['button', '', false, undefined],
    ['div', 'text', false, undefined],
    ['div', '', true, 'text'],
])('what <%s type="%s"> that is edited, %s, takes', (tag, type, editable, takes) => {
    expect(inputOf(tag, type, editable)).toBe(takes);
});
