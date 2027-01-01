// Several edits on one text, each seeing the ones before it, as the Rust crate's own tests of its
// `Session` have them.
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import { COMPACTS_PAST, JsonError, Limits, NewValue, parse, Session } from '../src/index.ts';
import { Live } from '../src/live.ts';

/** The session's changes, each as its range and its text, checked to give its text. */
function changes(session: Session): [number, number, string][] {
    const edits = session.edits();
    expect(edits.apply(session.original())).toBe(session.text());
    return edits.replacements().map(({ range, text }) => [range[0], range[1], text]);
}

/** What `make` throws, as its reason, its byte and its line. */
function refused(make: () => void): [string, number, number] {
    try {
        make();
    } catch (wrong) {
        if (wrong instanceof JsonError) {
            return [wrong.kind, wrong.at, wrong.line];
        }
        throw wrong;
    }
    throw new Error('it was made');
}

describe('a session', () => {
    test('sets a key after it was added', () => {
        const edited = new Session('{\n  "a": 1\n}\n');
        edited.put(['b'], NewValue.string('first'));
        edited.set(['b'], NewValue.string('second'));
        expect(edited.text()).toBe('{\n  "a": 1,\n  "b": "second"\n}\n');
        expect(changes(edited)).toEqual([[10, 10, ',\n  "b": "second"']]);
    });

    test('makes a nested path and then fills it', () => {
        const edited = new Session('{}');
        edited.put(['menu', 'open'], NewValue.string('Open'));
        edited.insert(['menu'], 'close', NewValue.string('Close'));
        edited.insertAt(['menu'], 0, 'new', NewValue.string('New'));
        expect(edited.text()).toBe(
            '{\n  "menu": {\n    "new": "New",\n    "open": "Open",\n    "close": "Close"\n  }\n}',
        );
        expect(changes(edited)).toHaveLength(1);
    });

    test('writes each edit in the layout the ones before it left', () => {
        const edited = new Session('{}', new Limits(), { indent: 4 });
        edited.put(['a'], NewValue.null());
        edited.put(['b'], NewValue.null());
        expect(edited.text()).toBe('{\n    "a": null,\n    "b": null\n}');
    });

    test('answers changes far apart as two, and keeps every other byte', () => {
        const text = '{ "a": [1, 2, 3], "b": "x", "c": true }';
        const edited = new Session(text);
        edited.set(['a', 0], NewValue.number('10'));
        edited.set(['c'], NewValue.bool(false));
        expect(edited.text()).toBe('{ "a": [10, 2, 3], "b": "x", "c": false }');
        expect(changes(edited)).toEqual([
            [8, 9, '10'],
            [33, 37, 'false'],
        ]);
        expect(edited.original()).toBe(text);
    });

    test('keeps a removal when a later edit is made past it', () => {
        const edited = new Session('{"a": 1, "b": 2, "c": 3}');
        edited.remove(['b']);
        edited.set(['c'], NewValue.number('4'));
        expect(edited.text()).toBe('{"a": 1, "c": 4}');
        expect(changes(edited)).toEqual([
            [7, 15, ''],
            [22, 23, '4'],
        ]);
    });

    test('answers a change within or across added text as one change', () => {
        const edited = new Session('{"a": 1}');
        edited.put(['b'], NewValue.number('2'));
        expect(edited.text()).toBe('{"a": 1,"b": 2}');
        edited.set(['b'], NewValue.number('20'));
        expect(changes(edited)).toEqual([[7, 7, ',"b": 20']]);
        edited.remove(['a']);
        expect(edited.text()).toBe('{"b": 20}');
        expect(changes(edited)).toEqual([[1, 7, '"b": 20']]);
    });

    test('leaves no change where an edit undoes one before it', () => {
        const text = '{\n  "a": 1\n}';
        const edited = new Session(text);
        edited.insert([], 'b', NewValue.number('2'));
        edited.remove(['b']);
        expect(edited.text()).toBe(text);
        expect(edited.edits().isEmpty()).toBe(true);
        edited.rename(['a'], 'z');
        expect(changes(edited)).toEqual([[5, 6, 'z']]);
        edited.rename(['z'], 'a');
        expect(edited.text()).toBe(text);
        expect(edited.edits().isEmpty()).toBe(true);
    });

    test('changes nothing where a value is set to what it says', () => {
        const edited = new Session('["b"]');
        edited.set([0], NewValue.string('b'));
        expect(edited.edits().isEmpty()).toBe(true);
    });

    test('changes nothing at a refused edit, and goes on', () => {
        const edited = new Session('{}');
        edited.put(['a'], NewValue.number('1'));
        const before = edited.text();
        expect(
            refused(() => {
                edited.insert([], 'a', NewValue.null());
            }),
        ).toEqual(['key_exists', 4, 2]);
        expect(edited.text()).toBe(before);
        expect(
            refused(() => {
                edited.remove(['missing']);
            })[0],
        ).toBe('no_path');
        expect(
            refused(() => {
                edited.rename([], 'x');
            })[0],
        ).toBe('no_path');
        expect(
            refused(() => {
                edited.insertAt([], 5, 'x', NewValue.null());
            })[0],
        ).toBe('no_path');
        expect(
            refused(() => {
                edited.set(['a', 'b'], NewValue.null());
            })[0],
        ).toBe('mismatch');
        edited.put(['b'], NewValue.number('2'));
        expect(edited.text()).toBe('{\n  "a": 1,\n  "b": 2\n}');
    });

    test('refuses an edit past the limits, and keeps the text', () => {
        const edited = new Session('{"a": 1}', new Limits(16));
        edited.put(['b'], NewValue.number('2'));
        const wrong = refused(() => {
            edited.put(['c'], NewValue.number('3'));
        });
        expect(wrong[0]).toBe('too_large');
        expect(edited.text()).toBe('{"a": 1,"b": 2}');
    });

    test('is not made on a text that is not JSON', () => {
        expect(() => new Session('{')).toThrow(JsonError);
        expect(refused(() => new Session(''))[0]).toBe('end');
    });

    test('shows its length and whether it changed, and not its text', () => {
        const edited = new Session('{"token": "hunter2"}');
        expect(JSON.stringify(edited)).toBe('{"bytes":20,"changed":false}');
        edited.set(['token'], NewValue.string('swordfish'));
        expect(JSON.stringify(edited)).toBe('{"bytes":22,"changed":true}');
        expect(inspect(edited)).not.toContain('swordfish');
        expect(inspect(edited.edits())).not.toContain('swordfish');
        expect(JSON.stringify(edited.edits())).toBe(
            '{"replacements":[{"range":[11,18],"bytes":9}]}',
        );
    });

    test('counts its changes in bytes of UTF-8', () => {
        const edited = new Session('{"é": "ü", "a": 1}');
        edited.set(['a'], NewValue.string('ß'));
        expect(changes(edited)).toEqual([[18, 19, '"ß"']]);
        expect(edited.text()).toBe('{"é": "ü", "a": "ß"}');
    });
});

describe('a session, at its edges', () => {
    test('has elements with no name, which only members have', () => {
        const live = new Live(parse('[1, {"a": 2}]').source);
        expect(live.nth(live.root, 0)?.name).toBe('');
        const object = live.nth(live.root, 1);
        expect(object === undefined ? undefined : live.nth(object, 0)?.name).toBe('a');
    });

    test('answers a change to the end of its text', () => {
        const edited = new Session('1');
        edited.set([], NewValue.number('2'));
        expect(changes(edited)).toEqual([[0, 1, '2']]);
    });

    test('shows its length and whether it changed', () => {
        const edited = new Session('[1]');
        edited.set([0], NewValue.number('22'));
        expect(inspect(edited)).toBe('Session { bytes: 4, changed: true }');
        // Of the same length, shorter to a start of what was given, and back.
        for (const [value, changed] of [
            ['13', true],
            ['1', true],
            ['12', false],
        ] as const) {
            const one = new Session('12');
            one.set([], NewValue.number(value));
            expect(one.toJSON()).toEqual({ bytes: value.length, changed });
        }
        // What follows a change is as it was, and is no reason to answer that nothing changed.
        const first = new Session('[1,2]');
        first.set([0], NewValue.number('3'));
        expect(first.toJSON()).toEqual({ bytes: 5, changed: true });
    });

    test('holds about its text through a long run of edits, and answers the changes', () => {
        const given = '{\n  "a": 1,\n  "secret": "s",\n  "b": 2\n}\n';
        const edited = new Session(given);
        edited.set(['b'], NewValue.string('kept'));
        const long = 'x'.repeat(1024);
        for (let round = 0; round < 500; round += 1) {
            for (const value of [long, 's']) {
                edited.set(['secret'], NewValue.string(value));
                expect(edited.held).toBeLessThanOrEqual(utf8Length(edited.text()) * COMPACTS_PAST);
            }
        }
        expect(edited.held).toBeLessThan(1024);
        expect(edited.original()).toBe(given);
        expect(edited.text()).toBe('{\n  "a": 1,\n  "secret": "s",\n  "b": "kept"\n}\n');
        expect(changes(edited)).toEqual([[36, 37, '"kept"']]);
        edited.set(['a'], NewValue.number('3'));
        expect(changes(edited)).toEqual([
            [9, 10, '3'],
            [36, 37, '"kept"'],
        ]);
        edited.set(['b'], NewValue.number('2'));
        expect(changes(edited)).toEqual([[9, 10, '3']]);
    });

    test('keeps where each byte was given once it has compacted', () => {
        const edited = new Session('{"a":"s"}');
        edited.insert([], 'b', NewValue.string('t'));
        edited.set(['a'], NewValue.string('x'.repeat(60)));
        expect(edited.runs).toBeUndefined();
        edited.set(['a'], NewValue.string('s'));
        expect(edited.held).toBe(17);
        expect(edited.runs).toBe(5);
        expect(edited.original()).toBe('{"a":"s"}');
        expect(edited.text()).toBe('{"a":"s","b":"t"}');
        expect(changes(edited)).toEqual([[8, 8, ',"b":"t"']]);
        edited.remove(['b']);
        expect(edited.edits().isEmpty()).toBe(true);
        expect(inspect(edited)).toBe('Session { bytes: 9, changed: false }');
    });

    test('compacts past four times its text, and not at four times', () => {
        const given = `[${'1,'.repeat(18)}1 ]`;
        expect(given).toHaveLength(40);
        const edited = new Session(given);
        for (let size = 38; size >= 10; size -= 2) {
            edited.remove([0]);
            expect([edited.text().length, edited.held]).toEqual([size, 40]);
        }
        edited.remove([0]);
        expect([edited.text().length, edited.held]).toEqual([8, 8]);
        expect(edited.text()).toBe('[1,1,1 ]');
        expect(changes(edited)).toEqual([[1, 33, '']]);
    });

    test('that does not compact holds what each edit wrote, and answers alike', () => {
        const given = '{"secret": "s"}';
        const kept = new Session(given, new Limits(), {}, false);
        const compacted = new Session(given);
        const long = 'x'.repeat(1024);
        for (const edited of [kept, compacted]) {
            for (let round = 0; round < 100; round += 1) {
                for (const value of [long, 't']) {
                    edited.set(['secret'], NewValue.string(value));
                }
            }
        }
        expect(kept.held).toBeGreaterThan(100 * 1024);
        expect(compacted.held).toBeLessThan(1024);
        expect(kept.text()).toBe(compacted.text());
        expect(changes(kept)).toEqual(changes(compacted));
        expect(changes(kept)).toEqual([[12, 13, 't']]);
    });

    test('compacts a text with a byte order mark and characters past ASCII', () => {
        const given = '\uFEFF{"é": "s", "b": 1}';
        const edited = new Session(given);
        for (let round = 0; round < 20; round += 1) {
            edited.set(['é'], NewValue.string('ü'.repeat(100)));
            edited.set(['é'], NewValue.string('s'));
        }
        edited.set(['b'], NewValue.number('2'));
        expect(edited.held).toBeLessThanOrEqual(utf8Length(edited.text()) * COMPACTS_PAST);
        expect(edited.text()).toBe('\uFEFF{"é": "s", "b": 2}');
        expect(changes(edited)).toEqual([[20, 21, '2']]);
    });
});

/** How many bytes `text` is in UTF-8. */
function utf8Length(text: string): number {
    return new TextEncoder().encode(text).length;
}
