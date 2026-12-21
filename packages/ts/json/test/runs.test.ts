// Many edits on one text: that each is the edit a document plans on the text as the ones before it
// left it, and how the work they take grows. The runs of the vectors were made by the Rust crate,
// and these are made here.
import { describe, expect, test } from 'vitest';

import { Span } from '../src/extent.ts';
import {
    type Edits,
    JsonError,
    Limits,
    NewValue,
    parse,
    Session,
    type Step,
} from '../src/index.ts';

/** Numbers that look random and are the same on each run. */
class Dice {
    #rolled: number;

    constructor(seed: number) {
        this.#rolled = seed;
    }

    /** A whole number below `sides`. */
    roll(sides: number): number {
        this.#rolled = (Math.imul(this.#rolled, 1_664_525) + 1_013_904_223) >>> 0;
        return Math.floor((this.#rolled / 2 ** 32) * sides);
    }

    of<T>(some: readonly T[]): T {
        const [one] = some.slice(this.roll(some.length));
        if (one === undefined) {
            throw new Error('there is nothing to roll for');
        }
        return one;
    }
}

const WHOLE = ['a', 'b', 'c', 'd', 'e"', 'é', '', '/x', 'z<', '\ufffd'];
const KEYS = [...WHOLE, '\ud800'];
const SPACES = ['', ' ', '\n', '\r\n  ', '\r', '\n\n\t', '  ', '\n  ', ' \r'];
const WORDS = ['null', 'true', '1.50', '""', '"a/b"', '"\\u00E9"', '"é\\/"', '"\\u003c"', '{ \r}'];

/** A text of JSON as no tool would lay it out, with keys it repeats. */
function written(dice: Dice, depth = 0): string {
    const object = dice.roll(2) === 0;
    if (depth > 3 || (depth > 0 && dice.roll(3) > 0)) {
        return dice.of(WORDS);
    }
    const space = dice.of(SPACES);
    const parts = Array.from({ length: dice.roll(7) }, () => {
        const before = dice.roll(4) === 0 ? dice.of(SPACES) : space;
        const key = JSON.stringify(dice.of(WHOLE)) + dice.of([':', ' : ', '\r\n:']);
        const after = dice.roll(4) === 0 ? dice.of(SPACES) : '';
        return before + (object ? key : '') + written(dice, depth + 1) + after;
    });
    return (object ? '{' : '[') + parts.join(',') + dice.of(SPACES) + (object ? '}' : ']');
}

/** What an edit makes, of a document or of a session. */
interface Editor<R> {
    set(path: readonly Step[], value: NewValue): R;
    put(path: readonly Step[], value: NewValue): R;
    insert(path: readonly Step[], key: string, value: NewValue): R;
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): R;
    remove(path: readonly Step[]): R;
    rename(path: readonly Step[], key: string): R;
}

/** An edit, as what makes it of an editor. */
function edit(dice: Dice): <R>(of: Editor<R>) => R {
    const path = Array.from({ length: dice.roll(4) }, () =>
        dice.roll(3) === 0 ? dice.roll(4) : dice.of(KEYS),
    );
    const [kind, key, index] = [dice.roll(8), dice.of(KEYS), dice.roll(4)];
    const value = dice.of([
        NewValue.null(),
        NewValue.bool(true),
        NewValue.number('1.50'),
        NewValue.string('é/<'),
        NewValue.array([NewValue.string('a/b'), NewValue.object([['b', NewValue.null()]])]),
        NewValue.raw('{"r":[1]}'),
    ]);
    return (of) => {
        switch (kind) {
            case 0:
                return of.set(path, value);
            case 1:
            case 2:
                return of.put(path, value);
            case 3:
                return of.insert(path, key, value);
            case 4:
                return of.insertAt(path, index, key, value);
            case 5:
                return of.rename(path, key);
            default:
                return of.remove(path);
        }
    };
}

/** What `make` answers, or its refusal, with where it is. */
function outcome(make: () => string): string {
    try {
        return make();
    } catch (wrong) {
        if (wrong instanceof JsonError) {
            return `${wrong.kind} at ${wrong.at} on ${wrong.line}`;
        }
        throw wrong;
    }
}

describe('a run of edits', () => {
    test('gives what the edits give one by one, each on the text read again', () => {
        for (let seed = 1; seed <= 600; seed += 1) {
            const dice = new Dice(seed);
            const text = dice.of(['', '\ufeff', '\n']) + written(dice) + dice.of(SPACES);
            const limits = dice.roll(4) === 0 ? new Limits(text.length + 20, 6) : new Limits();
            const [indent, lineEnd] = [
                dice.of([1, 'tab'] as const),
                dice.of(['lf', 'crlf'] as const),
            ];
            if (outcome(() => parse(text, limits).source.root.kind).includes(' at ')) {
                continue;
            }
            const edited = new Session(text, limits, { indent, lineEnd });
            for (let left = dice.roll(24); left > 0; left -= 1) {
                const [make, before] = [edit(dice), edited.text()];
                const alone = outcome(() =>
                    make<Edits>(parse(before, limits, { indent, lineEnd })).apply(before),
                );
                const run = outcome(() => {
                    make<unknown>(edited);
                    return edited.text();
                });
                expect(run, `seed ${seed}, in ${JSON.stringify(before)}`).toBe(alone);
            }
            expect(edited.edits().apply(text)).toBe(edited.text());
        }
    });

    test('writes half a character in a key as U+FFFD, and names the last that says it', () => {
        const edited = new Session('{"\ufffd":1,"b":2}');
        edited.insertAt([], 0, '\ud800', NewValue.null());
        edited.set(['\ufffd'], NewValue.number('3'));
        expect(edited.text()).toBe('{"\ufffd":null,"\ufffd":3,"b":2}');
        edited.rename(['b'], '\ud800');
        edited.set(['\ufffd'], NewValue.number('4'));
        expect(edited.text()).toBe('{"\ufffd":null,"\ufffd":3,"\ufffd":4}');
        edited.remove(['\ufffd']);
        expect(edited.text()).toBe('{}');
    });

    test('puts a key of half a character before the one it is written as, in keys in order', () => {
        const edited = new Session('{"a":1,"z":2,"\ufffd":3}');
        edited.insert([], '\ud800', NewValue.null());
        expect(edited.text()).toBe('{"a":1,"z":2,"\ufffd":null,"\ufffd":3}');
    });
});

/** How often the length of a part of a text is asked for while `make` runs: the work it takes. */
function work(make: () => void): number {
    const bytes = Object.getOwnPropertyDescriptor(Span.prototype, 'bytes');
    let asked = 0;
    Object.defineProperty(Span.prototype, 'bytes', {
        configurable: true,
        get(this: Span) {
            asked += 1;
            return this.end - this.start;
        },
    });
    try {
        make();
    } finally {
        Object.defineProperty(Span.prototype, 'bytes', bytes ?? {});
    }
    return asked;
}

describe('the work of a run of edits', () => {
    /** Eight times the text and the edits are about eight times the work, and not sixty-four. */
    function proportional(run: (count: number) => () => void): void {
        const [small, large] = [work(run(100)), work(run(800))];
        expect(large / small).toBeGreaterThan(4);
        expect(large / small).toBeLessThan(13);
    }

    const name = (at: number): string => `key${String(at).padStart(6, '0')}`;

    /** An object of `count` members over lines, and an object in it that has as many. */
    const long = (count: number): string => {
        const members = Array.from({ length: count }, (_, at) => [name(at), at] as const);
        const nested = Object.fromEntries(members);
        return JSON.stringify({ ...nested, nested }, undefined, 2);
    };

    test('is in proportion to the text and the edits together', () => {
        proportional((count) => {
            const edited = new Session(long(count));
            return () => {
                for (let at = 0; at < count; at += 1) {
                    edited.set([name(at)], NewValue.string('x'));
                    edited.insert([], `${name(at)}b`, NewValue.null());
                    edited.insertAt([], at, `after ${name(at)}`, NewValue.null());
                    edited.put(['nested', `${name(at)}b`], NewValue.null());
                    edited.rename([name(at)], `renamed ${name(at)}`);
                    expect(() => {
                        edited.insert([], `${name(at)}b`, NewValue.null());
                    }).toThrow(JsonError);
                }
                expect(edited.edits().apply(edited.original())).toBe(edited.text());
            };
        });
    });

    test.each([
        ['the first', () => 0],
        ['the last', (left: number) => left - 1],
    ])('is in proportion where %s of an array is taken out until none is left', (_, next) => {
        proportional((count) => {
            const edited = new Session(`[${Array.from({ length: count }, () => 1).join()}]`);
            return () => {
                for (let left = count; left > 0; left -= 1) {
                    edited.remove([next(left)]);
                }
                expect(edited.text()).toBe('[]');
            };
        });
    });

    test('is in proportion where members are added one after another', () => {
        proportional((count) => {
            const edited = new Session('{}');
            return () => {
                for (let at = 0; at < count; at += 1) {
                    edited.put([name(at)], NewValue.null());
                }
                expect(edited.text().split('\n')).toHaveLength(count + 2);
            };
        });
    });

    test('is in proportion where one key is repeated and all of it is taken out', () => {
        proportional((count) => {
            const edited = new Session(`{${'"a":1,"b":2,'.repeat(count)}"a":3}`);
            return () => {
                edited.remove(['a']);
                expect(edited.text()).toBe(`{${'"b":2,'.repeat(count).slice(0, -1)}}`);
            };
        });
    });
});
