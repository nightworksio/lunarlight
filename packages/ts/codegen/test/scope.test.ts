import { expect, test } from 'vitest';

import {
    type Casing,
    LANGUAGES,
    PLACES,
    type Refusal,
    Scope,
    type ScopeOptions,
    Unnamed,
} from '../src/index.ts';
import { source } from '../../tools/files.ts';
import { Roll } from '../src/scope.ts';

/** A scope of Rust's members, which tells names apart by every code unit. */
function members(options?: ScopeOptions): Scope {
    return new Scope('rust', 'member', options);
}

/** The name `scope` numbers `name` to, which is its own source. */
function number(scope: Scope, name: string, casing: Casing): string {
    return scope.numbered(name, casing, name).name;
}

/** Why `scope` does not take the name `text` is in `casing`. */
function unreported(scope: Scope, text: string, casing: Casing, source: string): Refusal {
    return refused(() => scope.reported(text, casing, source));
}

/** Why `call` takes no name. */
function refused(call: () => unknown): Refusal {
    try {
        call();
    } catch (error) {
        if (error instanceof Unnamed) {
            expect(error.kind).toBe(error.refusal.kind);
            return error.refusal;
        }
        throw error;
    }
    throw new Error('a name was taken');
}

test('a scope says what it is of', () => {
    const scope = new Scope('php', 'variable');
    expect(scope.language).toBe('php');
    expect(scope.place).toBe('variable');
    const taken = new Roll('python', 'type', false, undefined);
    expect(taken.language).toBe('python');
    expect(taken.place).toBe('type');
    expect(taken.size).toBe(0);
});

test('only the types and functions of PHP fold case unasked', () => {
    for (const language of LANGUAGES) {
        for (const place of PLACES) {
            const folds = language === 'php' && (place === 'type' || place === 'function');
            expect(new Scope(language, place).folds, `${language} ${place}`).toBe(folds);
            expect(new Scope(language, place, { folded: false }).folds).toBe(folds);
            expect(new Scope(language, place, { folded: true }).folds).toBe(true);
        }
    }
});

test('a free name is taken as it is and yields to nothing', () => {
    expect(members().numbered('user_id', 'snake', 'user-id')).toEqual({
        name: 'user_id',
        wanted: undefined,
        first: undefined,
    });
});

test('a taken name has the first number from two that frees it', () => {
    const scope = members();
    expect(number(scope, 'id', 'snake')).toBe('id');
    expect(scope.numbered('id', 'snake', 'ID')).toEqual({
        name: 'id_2',
        wanted: 'id',
        first: 'id',
    });
    expect(scope.numbered('id', 'snake', 'Id')).toEqual({
        name: 'id_3',
        wanted: 'id',
        first: 'id',
    });
});

test('what a name yielded to is the name wanted and the source that has it', () => {
    const scope = members();
    scope.numbered('pet', 'snake', 'the first');
    expect(scope.numbered('pet', 'snake', 'the second')).toEqual({
        name: 'pet_2',
        wanted: 'pet',
        first: 'the first',
    });
});

test('a number that is taken as a name is passed over', () => {
    const scope = members();
    expect(number(scope, 'id_2', 'snake')).toBe('id_2');
    expect(number(scope, 'id', 'snake')).toBe('id');
    // It yielded to the name it wanted, not to the number it passed over.
    expect(scope.numbered('id', 'snake', 'again')).toEqual({
        name: 'id_3',
        wanted: 'id',
        first: 'id',
    });
});

test('the number is a word joined as the casing joins one', () => {
    const cases: readonly (readonly [Casing, string, string])[] = [
        ['snake', 'user_id', 'user_id_2'],
        ['screaming_snake', 'USER_ID', 'USER_ID_2'],
        ['camel', 'userId', 'userId2'],
        ['pascal', 'UserId', 'UserId2'],
        // Two words of one letter are one run of capitals, which casing the name again would lower.
        ['pascal', 'XY', 'XY2'],
        ['pascal', 'V1', 'V1_2'],
        ['camel', 'v1', 'v1_2'],
        ['snake', 'v1', 'v1_2'],
    ];
    for (const [casing, name, numbered] of cases) {
        const scope = new Scope('rust', 'type');
        expect(number(scope, name, casing)).toBe(name);
        expect(number(scope, name, casing), casing).toBe(numbered);
    }
});

test('a name is numbered as it is written for the language', () => {
    const scope = members();
    expect(number(scope, 'type', 'snake')).toBe('r#type');
    // The number makes a name that is no keyword, so it is not raw.
    expect(number(scope, 'type', 'snake')).toBe('type_2');
    expect(number(scope, 'self', 'snake')).toBe('self_');
    expect(number(scope, '2fa', 'snake')).toBe('_2fa');
    expect(scope.numbered('2fa', 'snake', '2FA')).toEqual({
        name: '_2fa_2',
        wanted: '_2fa',
        first: '2fa',
    });

    const types = new Scope('php', 'type');
    expect(number(types, 'List', 'pascal')).toBe('List_');
    expect(number(types, 'List', 'pascal')).toBe('List2');
});

test('a name the caller keeps has an underscore after it', () => {
    const scope = new Scope('python', 'member', { keeping: ['list', 'int'] });
    expect(number(scope, 'list', 'snake')).toBe('list_');
    expect(number(scope, 'int', 'snake')).toBe('int_');
    expect(number(scope, 'lists', 'snake')).toBe('lists');
    expect(number(scope, 'list', 'snake')).toBe('list_2');
    expect(unreported(scope, 'int', 'snake', 'Int')).toEqual({
        kind: 'reserved',
        name: 'int',
        source: 'Int',
    });
    // A scope that keeps nothing takes the same names as they are.
    const plain = new Scope('python', 'member');
    expect(number(plain, 'list', 'snake')).toBe('list');
    plain.reported('int', 'snake', 'Int');
    expect(number(new Scope('python', 'member', { keeping: [] }), 'list', 'snake')).toBe('list');
});

test('names kept are compared as the scope compares names', () => {
    const exact = new Scope('rust', 'type', { keeping: ['Helper'] });
    expect(number(exact, 'HELPER', 'pascal')).toBe('HELPER');
    expect(number(exact, 'Helper', 'pascal')).toBe('Helper_');
    const folded = new Scope('rust', 'type', { folded: true, keeping: ['Helper'] });
    expect(number(folded, 'HELPER', 'pascal')).toBe('HELPER_');
    expect(unreported(folded, 'helper', 'snake', 'helper')).toEqual({
        kind: 'reserved',
        name: 'helper',
        source: 'helper',
    });
});

test('names that differ in case are two where the language tells them apart', () => {
    const scopes = [
        new Scope('rust', 'type'),
        new Scope('typescript', 'type'),
        new Scope('python', 'type'),
        new Scope('php', 'member'),
        new Scope('php', 'variable'),
    ];
    for (const scope of scopes) {
        expect(number(scope, 'Ab', 'pascal')).toBe('Ab');
        expect(number(scope, 'AB', 'pascal')).toBe('AB');
        expect(scope.reported('a b', 'camel', 'a b').name).toBe('aB');
    }
});

test('names that differ in case are one where the scope folds it', () => {
    const scopes = [
        new Scope('php', 'type'),
        new Scope('php', 'function'),
        new Scope('rust', 'type', { folded: true }),
        new Scope('php', 'member', { folded: true }),
    ];
    for (const scope of scopes) {
        expect(number(scope, 'Ab', 'pascal')).toBe('Ab');
        expect(scope.numbered('AB', 'pascal', 'a b')).toEqual({
            name: 'AB2',
            wanted: 'AB',
            first: 'Ab',
        });
        expect(unreported(scope, 'a-b', 'camel', 'a-b')).toEqual({
            kind: 'taken',
            name: 'aB',
            first: 'Ab',
            source: 'a-b',
        });
        // A number another name has in another case is taken too.
        expect(number(scope, 'ab', 'pascal')).toBe('ab3');
    }
});

test('only the capitals of ASCII are folded', () => {
    // The Kelvin sign is no `k`, and is a letter no name can hold.
    const scope = new Scope('php', 'type');
    expect(scope.reported('k', 'pascal', 'k').name).toBe('K');
    expect(unreported(scope, 'K', 'snake', 'K')).toEqual({
        kind: 'taken',
        name: 'k',
        first: 'k',
        source: 'K',
    });
    expect(unreported(scope, '\u{212a}', 'snake', 'kelvin')).toEqual({
        kind: 'malformed',
        name: '\u{212a}',
        source: 'kelvin',
        held: '\u{212a}',
    });
});

test('a name of nothing is empty in both calls', () => {
    const scope = members();
    expect(refused(() => scope.numbered('', 'snake', '--'))).toEqual({
        kind: 'empty',
        source: '--',
    });
    expect(unreported(scope, '', 'snake', '++')).toEqual({ kind: 'empty', source: '++' });
});

test('a text without a word is reported empty', () => {
    const scope = members({ names: 1 });
    const casings: readonly Casing[] = ['snake', 'pascal', 'kebab'];
    for (const text of ['...', '_', ' ', '\u{2026}', '\u{a0}\u{2013}', '-_-', '\ud800']) {
        for (const casing of casings) {
            expect(unreported(scope, text, casing, text), text).toEqual({
                kind: 'empty',
                source: text,
            });
        }
    }
    // Nothing was taken for any of them: there is room for the one name the scope holds.
    expect(scope.reported('a', 'snake', 'a').name).toBe('a');
});

test('a text that holds what a name would lose is malformed with the first of them', () => {
    const scope = members({ names: 1 });
    const casings: readonly Casing[] = ['snake', 'pascal', 'kebab'];
    const cases: readonly (readonly [string, string])[] = [
        ['caf\u{e9}', '\u{e9}'],
        ['\u{438}\u{43c}\u{44f}', '\u{438}'],
        ['\u{540d}\u{524d}', '\u{540d}'],
        ['cafe\u{301}', '\u{301}'],
        ['a \u{661}', '\u{661}'],
        // A letter beyond the first plane is one character, of two code units.
        ['a\u{1d400}', '\u{1d400}'],
        // A letter, a mark and a number that are each nothing but that.
        ['a\u{aa}', '\u{aa}'],
        ['a\u{20d0}', '\u{20d0}'],
        ['a\u{bd}', '\u{bd}'],
        // The first of several, whatever stands before it and after.
        ['a\u{2026}\u{431}\u{e9}', '\u{431}'],
        ['\u{e9}\u{431}', '\u{e9}'],
        // One alone, which gives no word either.
        ['\u{e9}', '\u{e9}'],
    ];
    for (const [text, held] of cases) {
        for (const casing of casings) {
            expect(unreported(scope, text, casing, 'said'), text).toEqual({
                kind: 'malformed',
                name: text,
                source: 'said',
                held,
            });
        }
    }
    // Nothing was taken for any of them: there is room for the one name the scope holds.
    expect(scope.reported('a', 'snake', 'a').name).toBe('a');
});

test('what ends a word beyond ASCII ends one as a full stop does', () => {
    const cases: readonly (readonly [string, string])[] = [
        ['It\u{2019}s done\u{2026}', 'it_s_done'],
        ['a \u{2013} b', 'a_b'],
        ['a\u{a0}b', 'a_b'],
        ['a.b', 'a_b'],
        // A symbol, a format character and a letter of ASCII are no character a name loses.
        ['a\u{20ac}', 'a'],
        ['a\u{200b}b', 'a_b'],
        ['z9', 'z9'],
    ];
    for (const [text, name] of cases) {
        expect(members().reported(text, 'snake', text).name, text).toBe(name);
    }
});

/** The runs of the crate's table of marks, each by its first and last code point. */
function marks(): (readonly [number, number])[] {
    const line = String(source('crates/lunarlight-unicode/data/marks.txt').split('\n')[1]);
    return line
        .split(' ')
        .slice(1)
        .map((word) => {
            const ends = word.split('-').map((end) => Number.parseInt(end, 16));
            return [Number(ends[0]), Number(ends.at(-1))];
        });
}

test('a mark is held at each end of every run of the table, and nothing beside one', () => {
    const runs = marks();
    expect(runs).toHaveLength(327);
    expect(runs[0]).toEqual([0x300, 0x36f]);
    expect(runs.at(-1)).toEqual([0xe0100, 0xe01ef]);
    const mark = (code: number): boolean =>
        runs.some(([first, last]) => first <= code && code <= last);
    for (const [first, last] of runs) {
        for (const code of [first - 1, first, last, last + 1]) {
            const character = String.fromCodePoint(code);
            const text = `a${character}`;
            // Beside a run stands a letter or a number, as the engine has them, or nothing a
            // name would lose.
            if (mark(code) || /[\p{Alphabetic}\p{N}]/u.test(character)) {
                expect(unreported(members(), text, 'snake', 's'), text).toEqual({
                    kind: 'malformed',
                    name: text,
                    source: 's',
                    held: character,
                });
            } else {
                expect(members().reported(text, 'snake', 's').name, text).toBe('a');
            }
        }
    }
    // One of each, said outright: the ends of a run, a run of one, and what stands beside them.
    for (const code of [0x300, 0x36f, 0x9bc, 0x20d0, 0x20f0, 0xe0100, 0xe01ef]) {
        const text = `a${String.fromCodePoint(code)}`;
        expect(unreported(members(), text, 'snake', 's'), text).toHaveProperty(
            'held',
            String.fromCodePoint(code),
        );
    }
    for (const code of [0x2ff, 0x20cf, 0x20f1, 0xe01f0]) {
        const text = `a${String.fromCodePoint(code)}`;
        expect(members().reported(text, 'snake', 's').name, text).toBe('a');
    }
});

test('a name that is numbered is held to ASCII with no character named', () => {
    const refusal = refused(() => members().numbered('caf\u{e9}', 'snake', 'said'));
    expect(refusal).toStrictEqual({ kind: 'malformed', name: 'caf\u{e9}', source: 'said' });
});

test('a text that is reported is cased here', () => {
    const cases: readonly (readonly [string, Casing, string])[] = [
        ['a.b', 'snake', 'a_b'],
        ['a_b', 'snake', 'a_b'],
        ['A B', 'snake', 'a_b'],
        ['a.b', 'screaming_snake', 'A_B'],
        ['user-id', 'camel', 'userId'],
        ['user id', 'pascal', 'UserId'],
        ['v1 2', 'pascal', 'V1_2'],
        ['HTTPServer', 'snake', 'http_server'],
        ['r#type', 'snake', 'r_type'],
        ['a$', 'snake', 'a'],
        ['a\n', 'snake', 'a'],
        // What ends a word beyond ASCII ends one and is in no name.
        ['caf\u{2026}', 'snake', 'caf'],
        ['a\u{200d}b', 'snake', 'a_b'],
    ];
    for (const [text, casing, name] of cases) {
        const scope = new Scope('python', 'member');
        // A name that is reported yielded to none.
        expect(scope.reported(text, casing, 'told'), text).toEqual({
            name,
            wanted: undefined,
            first: undefined,
        });
        // It is the name the scope holds for the source.
        expect(unreported(scope, text, casing, 'again')).toEqual({
            kind: 'taken',
            name,
            first: 'told',
            source: 'again',
        });
    }
});

test('a name that holds what no name holds is malformed where it is numbered', () => {
    const names = [
        'a-b',
        'a b',
        'a.b',
        '-ab',
        'caf\u{e9}',
        'a$',
        'r#type',
        '\u{430}',
        'a\n',
        '\ud800',
    ];
    for (const name of names) {
        const scope = new Scope('typescript', 'variable');
        expect(
            refused(() => scope.numbered(name, 'camel', 'said')),
            name,
        ).toEqual({
            kind: 'malformed',
            name,
            source: 'said',
        });
    }
    const scope = members();
    expect(number(scope, 'a_b9', 'snake')).toBe('a_b9');
    expect(number(scope, '_Z0', 'snake')).toBe('_Z0');
});

test('a digit first is respelled where numbered and malformed where reported', () => {
    const scope = members();
    expect(number(scope, '9lives', 'snake')).toBe('_9lives');
    expect(unreported(scope, '9lives', 'snake', '9 lives')).toEqual({
        kind: 'malformed',
        name: '9lives',
        source: '9 lives',
    });
    // A digit that leads the first word leads the name.
    expect(unreported(scope, '9 lives', 'snake', '9 lives')).toEqual({
        kind: 'malformed',
        name: '9_lives',
        source: '9 lives',
    });
    const casings: readonly Casing[] = ['camel', 'pascal', 'screaming_snake'];
    for (const casing of casings) {
        expect(unreported(scope, '0', casing, 'zero')).toEqual({
            kind: 'malformed',
            name: '0',
            source: 'zero',
        });
    }
    expect(scope.reported('lives9', 'snake', 'lives 9').name).toBe('lives9');
    expect(scope.reported('a 9', 'snake', 'a 9').name).toBe('a_9');
});

test('no name is in kebab case', () => {
    const scope = members();
    expect(refused(() => scope.numbered('user', 'kebab', 'User'))).toEqual({
        kind: 'malformed',
        name: 'user',
        source: 'User',
    });
    expect(unreported(scope, 'User', 'kebab', 'User')).toEqual({
        kind: 'malformed',
        name: 'user',
        source: 'User',
    });
    expect(unreported(scope, 'user id', 'kebab', 'user id')).toEqual({
        kind: 'malformed',
        name: 'user-id',
        source: 'user id',
    });
    // Nothing was taken for any of them.
    expect(number(scope, 'user', 'snake')).toBe('user');
});

test('a word the language keeps is reported and not respelled', () => {
    const scope = members();
    expect(unreported(scope, 'Type', 'snake', 'Type')).toEqual({
        kind: 'reserved',
        name: 'type',
        source: 'Type',
    });
    scope.reported('Kind', 'snake', 'Kind');
    // Nothing is respelled: the word in another case is a name.
    expect(scope.reported('type', 'pascal', 'type').name).toBe('Type');
    expect(unreported(new Scope('php', 'type'), 'list', 'screaming_snake', 'list')).toEqual({
        kind: 'reserved',
        name: 'LIST',
        source: 'list',
    });
    // A property of TypeScript can be `class`, and a variable cannot.
    new Scope('typescript', 'member').reported('class', 'snake', 'class');
    expect(unreported(new Scope('typescript', 'variable'), 'class', 'snake', 'class')).toEqual({
        kind: 'reserved',
        name: 'class',
        source: 'class',
    });
});

test('two sources of one name are reported with both', () => {
    const scope = members();
    expect(scope.reported('user-id', 'snake', 'user-id').name).toBe('user_id');
    expect(unreported(scope, 'userId', 'snake', 'userId')).toEqual({
        kind: 'taken',
        name: 'user_id',
        first: 'user-id',
        source: 'userId',
    });
    // The second took nothing, so the first still has the name.
    expect(unreported(scope, 'UserID', 'snake', 'UserID')).toEqual({
        kind: 'taken',
        name: 'user_id',
        first: 'user-id',
        source: 'UserID',
    });
});

test('two spellings of one key clash in each place a key is named in', () => {
    const places: readonly (readonly [Scope, Casing, string])[] = [
        [new Scope('rust', 'function'), 'snake', 'a_b'],
        [new Scope('rust', 'variable'), 'snake', 'a_b'],
        [new Scope('php', 'member'), 'screaming_snake', 'A_B'],
    ];
    for (const [scope, casing, name] of places) {
        expect(scope.reported('a.b', casing, 'a.b').name).toBe(name);
        expect(unreported(scope, 'a_b', casing, 'a_b')).toEqual({
            kind: 'taken',
            name,
            first: 'a.b',
            source: 'a_b',
        });
    }
});

test('a call that is refused leaves the scope as it was', () => {
    const scope = new Scope('rust', 'function', { keeping: ['helper'], names: 2, length: 7 });
    scope.reported('a.b', 'snake', 'a.b');
    const refusals: readonly (readonly [string, Casing, Refusal])[] = [
        ['...', 'snake', { kind: 'empty', source: 's' }],
        [
            'caf\u{e9}',
            'snake',
            { kind: 'malformed', name: 'caf\u{e9}', source: 's', held: '\u{e9}' },
        ],
        ['9', 'snake', { kind: 'malformed', name: '9', source: 's' }],
        ['a b', 'kebab', { kind: 'malformed', name: 'a-b', source: 's' }],
        ['a.b.c.d.e', 'snake', { kind: 'long', name: 'a_b_c_d_e', source: 's', most: 7 }],
        ['fn', 'snake', { kind: 'reserved', name: 'fn', source: 's' }],
        ['Helper', 'snake', { kind: 'reserved', name: 'helper', source: 's' }],
        ['a_b', 'snake', { kind: 'taken', name: 'a_b', first: 'a.b', source: 's' }],
    ];
    for (const [text, casing, refusal] of refusals) {
        expect(unreported(scope, text, casing, 's'), text).toEqual(refusal);
    }
    // The first still has its name, and there is room for one more and no more.
    expect(unreported(scope, 'A B', 'snake', 't')).toEqual({
        kind: 'taken',
        name: 'a_b',
        first: 'a.b',
        source: 't',
    });
    expect(scope.reported('a.b.c.d', 'snake', 't').name).toBe('a_b_c_d');
    expect(unreported(scope, 'x', 'snake', 'u')).toEqual({ kind: 'full', source: 'u', most: 2 });
});

test('both calls share the names of one scope', () => {
    const scope = members();
    scope.reported('id', 'snake', 'reported');
    expect(scope.numbered('id', 'snake', 'numbered')).toEqual({
        name: 'id_2',
        wanted: 'id',
        first: 'reported',
    });
    expect(unreported(scope, 'id_2', 'snake', 'again')).toEqual({
        kind: 'taken',
        name: 'id_2',
        first: 'numbered',
        source: 'again',
    });
});

test('a scope holds as many names as it is bounded to', () => {
    const scope = members({ names: 2 });
    expect(number(scope, 'a', 'snake')).toBe('a');
    scope.reported('b', 'snake', 'B');
    expect(refused(() => scope.numbered('c', 'snake', 'C'))).toEqual({
        kind: 'full',
        source: 'C',
        most: 2,
    });
    expect(unreported(scope, 'd', 'snake', 'D')).toEqual({ kind: 'full', source: 'D', most: 2 });
    // A name of nothing is empty before the scope is full.
    expect(unreported(scope, '', 'snake', 'E')).toEqual({ kind: 'empty', source: 'E' });

    const none = members({ names: 0 });
    expect(refused(() => none.numbered('a', 'snake', 'A'))).toEqual({
        kind: 'full',
        source: 'A',
        most: 0,
    });
    expect(unreported(none, 'a', 'snake', 'A')).toEqual({ kind: 'full', source: 'A', most: 0 });
});

test('a scope holds a thousand and twenty-four names unasked', () => {
    expect(Scope.NAMES).toBe(1024);
    const scope = members();
    for (let at = 0; at < Scope.NAMES; at++) {
        scope.reported(`n${String(at)}`, 'snake', 'n');
    }
    expect(unreported(scope, 'one_more', 'snake', 'last')).toEqual({
        kind: 'full',
        source: 'last',
        most: 1024,
    });
    expect(refused(() => scope.numbered('one_more', 'snake', 'last'))).toEqual({
        kind: 'full',
        source: 'last',
        most: 1024,
    });
});

test('a name is as long as the scope is bounded to', () => {
    const scope = members({ length: 4 });
    scope.reported('abc', 'snake', 'under');
    scope.reported('abcd', 'snake', 'at');
    expect(unreported(scope, 'abcde', 'snake', 'over')).toEqual({
        kind: 'long',
        name: 'abcde',
        source: 'over',
        most: 4,
    });
    expect(number(scope, 'xyz', 'snake')).toBe('xyz');
    expect(number(scope, 'wxyz', 'snake')).toBe('wxyz');
    expect(refused(() => scope.numbered('vwxyz', 'snake', 'over'))).toEqual({
        kind: 'long',
        name: 'vwxyz',
        source: 'over',
        most: 4,
    });
});

test('a name is two hundred and fifty-five bytes unasked', () => {
    expect(Scope.LENGTH).toBe(255);
    const scope = members();
    scope.reported('a'.repeat(255), 'snake', 'at');
    expect(unreported(scope, 'a'.repeat(256), 'snake', 'over')).toEqual({
        kind: 'long',
        name: 'a'.repeat(256),
        source: 'over',
        most: 255,
    });
    expect(number(scope, 'b'.repeat(255), 'snake')).toBe('b'.repeat(255));
    expect(refused(() => scope.numbered('b'.repeat(256), 'snake', 'over'))).toEqual({
        kind: 'long',
        name: 'b'.repeat(256),
        source: 'over',
        most: 255,
    });
});

test('the length bound is of the name as it is written', () => {
    // The name fits and its number does not, and neither does a keyword written raw.
    const scope = members({ length: 4 });
    expect(number(scope, 'abcd', 'snake')).toBe('abcd');
    expect(refused(() => scope.numbered('abcd', 'snake', 'again'))).toEqual({
        kind: 'long',
        name: 'abcd_2',
        source: 'again',
        most: 4,
    });
    expect(refused(() => scope.numbered('type', 'snake', 'Type'))).toEqual({
        kind: 'long',
        name: 'r#type',
        source: 'Type',
        most: 4,
    });
    // Neither took a name: the scope holds the one it had.
    expect(unreported(scope, 'abcd', 'snake', 'third')).toEqual({
        kind: 'taken',
        name: 'abcd',
        first: 'abcd',
        source: 'third',
    });
    const wide = members({ length: 6 });
    expect(number(wide, 'type', 'snake')).toBe('r#type');
    expect(number(wide, 'abcd', 'snake')).toBe('abcd');
    expect(number(wide, 'abcd', 'snake')).toBe('abcd_2');
});

test('a bound is a whole number from nothing up', () => {
    for (const bound of [-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, 2 ** 53]) {
        const message = `a bound is a whole number from 0, not ${String(bound)}`;
        expect(() => members({ names: bound })).toThrow(new RangeError(message));
        expect(() => members({ length: bound })).toThrow(new RangeError(message));
    }
    members({ names: 0, length: 0 });
    members({ names: Number.MAX_SAFE_INTEGER, length: Number.MAX_SAFE_INTEGER });
});

test('what is wrong with a name is the first fault in the order they are listed', () => {
    // Malformed before long.
    const short = members({ length: 2 });
    expect(unreported(short, '9ab', 'snake', 's').kind).toBe('malformed');
    expect(unreported(short, 'a-b', 'kebab', 's').kind).toBe('malformed');
    // Empty before malformed.
    expect(unreported(short, '-', 'kebab', 's').kind).toBe('empty');
    // What a name would lose before empty, and before any other.
    expect(unreported(short, '\u{e9}', 'kebab', 's')).toHaveProperty('held', '\u{e9}');
    expect(unreported(short, '9 \u{e9}', 'snake', 's')).toHaveProperty('held', '\u{e9}');
    // Long before reserved.
    expect(unreported(short, 'type', 'snake', 's').kind).toBe('long');
    expect(unreported(short, 'fn', 'snake', 's').kind).toBe('reserved');
    // Taken before full.
    const one = members({ names: 1 });
    one.reported('a', 'snake', 'first');
    expect(unreported(one, 'a', 'snake', 'second').kind).toBe('taken');
    // Malformed before full where a name is numbered, and full before long.
    const none = members({ names: 0, length: 1 });
    expect(refused(() => none.numbered('a-b', 'snake', 's')).kind).toBe('malformed');
    expect(refused(() => none.numbered('ab', 'kebab', 's')).kind).toBe('malformed');
    expect(refused(() => none.numbered('ab', 'snake', 's')).kind).toBe('full');
});

test("a generator's own names are taken within no bound", () => {
    const taken = new Roll('rust', 'member', false, undefined);
    expect(taken.take('field', 'snake', '+')).toEqual({ name: 'field', yielded: undefined });
    expect(taken.take('field', 'snake', '-')).toEqual({ name: 'field_2', yielded: ['field', '+'] });
    expect(taken.size).toBe(2);
    expect(taken.take('a'.repeat(300), 'snake', 'long').name).toBe('a'.repeat(300));
    // Finding a name free takes none.
    expect(taken.free('other', 'snake')).toEqual({ name: 'other', yielded: undefined });
    expect(taken.size).toBe(3);
    expect(taken.source('other')).toBeUndefined();
});

test('each refusal has a kind and says what it is', () => {
    const cases: readonly (readonly [Refusal, string])[] = [
        [{ kind: 'empty', source: '--' }, '`--` gives no name'],
        [
            { kind: 'taken', name: 'user_id', first: 'user-id', source: 'userId' },
            '`user_id` names both `user-id` and `userId`',
        ],
        [
            { kind: 'reserved', name: 'type', source: 'Type' },
            '`type`, which names `Type`, is a word that is kept',
        ],
        [{ kind: 'malformed', name: 'a-b', source: 'a b' }, '`a-b`, which names `a b`, is no name'],
        [
            { kind: 'malformed', name: 'caf\u{e9}', source: 'menu', held: '\u{e9}' },
            '`caf\u{e9}`, which names `menu`, holds `\u{e9}` (U+00E9), which no name can hold',
        ],
        [
            { kind: 'malformed', name: 'a\u{1d400}', source: 'bold', held: '\u{1d400}' },
            '`a\u{1d400}`, which names `bold`, holds `\u{1d400}` (U+1D400), which no name can hold',
        ],
        [
            { kind: 'long', name: 'abcde', source: 'a b c d e', most: 4 },
            'the name of `a b c d e` is longer than 4 bytes',
        ],
        [
            { kind: 'full', source: 'last', most: 2 },
            '`last` is one name more than the 2 a scope holds',
        ],
    ];
    for (const [refusal, said] of cases) {
        const unnamed = new Unnamed(refusal);
        expect(unnamed).toBeInstanceOf(Error);
        expect(unnamed.name).toBe('Unnamed');
        expect(unnamed.kind).toBe(refusal.kind);
        expect(unnamed.refusal).toBe(refusal);
        expect(unnamed.message).toBe(said);
    }
});
