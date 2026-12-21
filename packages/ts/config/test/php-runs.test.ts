// Runs of edits over generated PHP files, each held to what a model of the array says it holds once
// the edit is made, as the Rust crate's own run is.
import { expect, test } from 'vitest';

import { ConfigError, Php, PhpValue } from '../src/index.ts';
import { chars } from '../src/php-layout.ts';
import { quoted } from '../src/php-literal.ts';

/** `value`, which a run knows is there. */
function defined<T>(value: T | undefined): T {
    if (value === undefined) {
        throw new Error('a value a run knows is there is not');
    }
    return value;
}

/** A small, fixed source of numbers, so that a failure is found again. */
class Dice {
    #state: bigint;

    constructor(seed: number) {
        this.#state = BigInt(seed) * 0x9e3779b97f4a7c15n;
        this.#state = (this.#state & ((1n << 64n) - 1n)) | 1n;
    }

    roll(bound: number): number {
        const mask = (1n << 64n) - 1n;
        this.#state ^= (this.#state << 13n) & mask;
        this.#state ^= this.#state >> 7n;
        this.#state ^= (this.#state << 17n) & mask;
        return Number(this.#state % BigInt(bound));
    }

    chance(oneIn: number): boolean {
        return this.roll(oneIn) === 0;
    }

    pick(from: readonly string[]): string {
        return defined(from[this.roll(from.length)]);
    }
}

/** What the file's array holds, as the model has it. */
type Model =
    | { readonly kind: 'text'; readonly said: string }
    | { readonly kind: 'map'; readonly entries: [string, Model][] }
    | { readonly kind: 'list'; readonly items: Model[] }
    | { readonly kind: 'expression'; readonly written: string };

function value(model: Model): PhpValue {
    switch (model.kind) {
        case 'text':
            return PhpValue.text(model.said);
        case 'map':
            return PhpValue.array(model.entries.map(([key, held]) => [key, value(held)]));
        case 'list':
            return PhpValue.array(model.items.map((held, index) => [String(index), value(held)]));
        default:
            return PhpValue.expression();
    }
}

function clone(model: Model): Model {
    switch (model.kind) {
        case 'map':
            return { kind: 'map', entries: model.entries.map(([key, held]) => [key, clone(held)]) };
        case 'list':
            return { kind: 'list', items: model.items.map(clone) };
        default:
            return model;
    }
}

/** The node at `steps` of `model`, with the array it is in and its place there. */
function walk(model: Model, steps: readonly string[]): Model | undefined {
    let node: Model | undefined = model;
    for (const step of steps) {
        if (node?.kind === 'map') {
            node = node.entries.find(([key]) => key === step)?.[1];
        } else if (node?.kind === 'list' && /^(0|[1-9]\d*)$/u.test(step)) {
            node = node.items[Number(step)];
        } else {
            return undefined;
        }
    }
    return node;
}

/** `model` with the node at `steps`, which it has, made `fresh`. */
function replaced(model: Model, steps: readonly string[], fresh: Model): void {
    const parent = walk(model, steps.slice(0, -1));
    const last = defined(steps.at(-1));
    if (parent?.kind === 'map') {
        const entry = defined(parent.entries.find(([key]) => key === last));
        entry[1] = fresh;
    } else if (parent?.kind === 'list') {
        parent.items[Number(last)] = fresh;
    }
}

const KEYS = ['a', 'b', 'name', "it's", 'x y', '7', '', 'é', '$k'];
const SAID = ['a', ' ', '$', '{', "'", '"', '\\', '\n', '\t', 'é', '$x', '{$', '1'];
const EXPRESSIONS = [
    "env('A', 'b')",
    'true',
    '42',
    'Foo::class',
    '"hi $name"',
    '[1] + $x',
    'fn () => [1]',
];

function said(dice: Dice): string {
    return Array.from({ length: dice.roll(5) }, () => dice.pick(SAID)).join('');
}

/** A random array, `depth` deep at most. */
function model(dice: Dice, depth: number): Model {
    const count = dice.roll(4);
    const node = (): Model => {
        const kind = dice.roll(depth === 0 ? 2 : 4);
        if (kind === 0) {
            return { kind: 'text', said: said(dice) };
        }
        return kind === 1
            ? { kind: 'expression', written: dice.pick(EXPRESSIONS) }
            : model(dice, depth - 1);
    };
    if (dice.chance(3)) {
        return { kind: 'list', items: Array.from({ length: count }, node) };
    }
    const entries: [string, Model][] = [];
    for (let index = 0; index < count; index += 1) {
        const key = dice.pick(KEYS);
        if (entries.every(([there]) => there !== key)) {
            entries.push([key, node()]);
        }
    }
    return { kind: 'map', entries };
}

/** `model` written as PHP, in a random style, at `indent`. */
function written(dice: Dice, held: Model, indent: string): string {
    if (held.kind === 'text') {
        return quoted(held.said, dice.chance(2) ? "'" : '"');
    }
    if (held.kind === 'expression') {
        return held.written;
    }
    const entries: [string | undefined, Model][] =
        held.kind === 'map' ? held.entries : held.items.map((item) => [undefined, item]);
    const lined = dice.roll(3) > 0;
    const [open, close] = dice.chance(4) ? ['array(', ')'] : ['[', ']'];
    const trailing = dice.roll(3) > 0;
    const aligned = lined && dice.chance(2);
    const inner = `${indent}    `;
    const widest = Math.max(
        0,
        ...entries.flatMap(([key]) => (key === undefined ? [] : [chars(key) + 2])),
    );
    const parts = entries.map(([key, item]) => {
        const shown = written(dice, item, inner);
        let head = '';
        if (key !== undefined) {
            head =
                /^(0|-?[1-9]\d*)$/u.test(key) && dice.chance(2)
                    ? key
                    : quoted(key, dice.chance(3) ? '"' : "'");
            const pad = aligned ? Math.max(widest + 1 - chars(head), 1) : 1;
            head = `${head}${' '.repeat(pad)}=> `;
        }
        const roll = dice.roll(6);
        let comment = '';
        if (roll === 0 && lined) {
            comment = `// about it\n${inner}`;
        } else if (roll === 1 && lined) {
            comment = `/**\n${inner} * About it.\n${inner} */\n${inner}`;
        } else if (roll === 2) {
            comment = '/* it */ ';
        }
        return `${comment}${head}${shown}`;
    });
    if (parts.length === 0) {
        return `${open}${close}`;
    }
    if (!lined) {
        const comma = trailing && dice.chance(3) ? ',' : '';
        return `${open}${parts.join(', ')}${comma}${close}`;
    }
    const lines = parts.map((part, index) => {
        const comma = index + 1 < parts.length || trailing ? ',' : '';
        const note = dice.chance(5) ? ' // note' : '';
        const blank = dice.chance(5) ? '\n' : '';
        return `${inner}${part}${comma}${note}\n${blank}`;
    });
    return `${open}\n${lines.join('')}${indent}${close}`;
}

/** `model` with each expression in it a text, as a value is written. */
function writtenOnly(held: Model): Model {
    switch (held.kind) {
        case 'expression':
            return { kind: 'text', said: held.written };
        case 'map':
            return {
                kind: 'map',
                entries: held.entries.map(([key, item]) => [key, writtenOnly(item)]),
            };
        case 'list':
            return { kind: 'list', items: held.items.map(writtenOnly) };
        default:
            return held;
    }
}

/** A path the model has, a step past it, or a step that names nothing. */
function path(dice: Dice, held: Model): string[] {
    const steps: string[] = [];
    let node = held;
    for (;;) {
        const keys: [string, Model][] =
            node.kind === 'map'
                ? node.entries
                : node.kind === 'list'
                  ? node.items.map((item, index) => [String(index), item])
                  : [];
        if (keys.length === 0 || dice.chance(3)) {
            if (dice.chance(4)) {
                steps.push(dice.pick(KEYS));
            }
            return steps;
        }
        const [key, next] = defined(keys[dice.roll(keys.length)]);
        steps.push(key);
        node = next;
    }
}

/** What an edit is answered: done, or refused for a kind of reason. */
type Answer = 'ok' | 'no_path' | 'mismatch' | 'key_exists';

/** What `edit` of `file` is answered. */
function answered(edit: () => void): string {
    try {
        edit();
        return 'ok';
    } catch (error) {
        if (error instanceof ConfigError) {
            return error.kind;
        }
        throw error;
    }
}

/**
 * One random edit of `file`, made to `held` too: what the file answered and what the model says it
 * is answered. Nothing for an edit the model does not follow, which is not made.
 */
function edit(
    dice: Dice,
    file: Php,
    held: Model,
    steps: string[],
    key: string,
    fresh: Model,
): [string, Answer] | undefined {
    let depth = 0;
    let node: Model = held;
    while (depth < steps.length) {
        const next = walk(node, [defined(steps[depth])]);
        if (next === undefined) {
            break;
        }
        node = next;
        depth += 1;
    }
    const found = depth === steps.length;
    const missing: Answer =
        !found && (node.kind === 'text' || node.kind === 'expression') ? 'mismatch' : 'no_path';
    const last = steps.at(-1);
    const parent = walk(held, steps.slice(0, -1));
    switch (dice.roll(6)) {
        case 0: {
            const answer = answered(() => {
                file.set(steps, value(fresh));
            });
            if (steps.length === 0) {
                return [answer, 'no_path'];
            }
            if (!found) {
                return [answer, missing];
            }
            if (answer === 'ok') {
                replaced(held, steps, clone(fresh));
            }
            return [answer, 'ok'];
        }
        case 1: {
            if (
                last === undefined ||
                parent?.kind !== 'map' ||
                parent.entries.some(([there]) => there === last)
            ) {
                return undefined;
            }
            const index = dice.roll(parent.entries.length + 2);
            const answer = answered(() => {
                file.insertAt(steps.slice(0, -1), index, last, value(fresh));
            });
            if (index > parent.entries.length) {
                return [answer, 'no_path'];
            }
            if (answer === 'ok') {
                parent.entries.splice(index, 0, [last, clone(fresh)]);
            }
            return [answer, 'ok'];
        }
        case 2: {
            let want: Answer = missing;
            let take = (): unknown => undefined;
            if (last === undefined) {
                want = 'no_path';
            } else if (parent?.kind === 'map') {
                const at = parent.entries.findIndex(([there]) => there === last);
                want = at < 0 ? 'no_path' : 'ok';
                take = () => parent.entries.splice(at, 1);
            } else if (parent?.kind === 'list') {
                const at = /^(0|[1-9]\d*)$/u.test(last) ? Number(last) : -1;
                if (at >= 0 && at + 1 < parent.items.length) {
                    // Taking out an element before others numbers them again.
                    return undefined;
                }
                want = at >= 0 && at + 1 === parent.items.length ? 'ok' : 'no_path';
                take = () => parent.items.pop();
            }
            const answer = answered(() => {
                file.remove(steps);
            });
            if (answer === 'ok' && want === 'ok') {
                take();
            }
            return [answer, want];
        }
        case 3: {
            if (last === undefined || parent?.kind !== 'map') {
                return undefined;
            }
            const entry = parent.entries.find(([there]) => there === last);
            if (entry === undefined) {
                return undefined;
            }
            let want: Answer = 'ok';
            if (key !== last && parent.entries.some(([there]) => there === key)) {
                want = 'key_exists';
            }
            const answer = answered(() => {
                file.rename(steps, key);
            });
            if (answer === 'ok' && want === 'ok') {
                entry[0] = key;
            }
            return [answer, want];
        }
        default: {
            const wrapped = (from: number): Model =>
                steps
                    .slice(from)
                    .reduceRight<Model>(
                        (inner, step) => ({ kind: 'map', entries: [[step, inner]] }),
                        clone(fresh),
                    );
            const at = defined(walk(held, steps.slice(0, depth)));
            let want: Answer = 'ok';
            let make = (): unknown => undefined;
            const step = steps[depth] ?? '';
            if (steps.length === 0) {
                want = 'no_path';
            } else if (found) {
                make = () => {
                    replaced(held, steps, clone(fresh));
                };
            } else if (at.kind === 'map') {
                make = () => at.entries.push([step, wrapped(depth + 1)]);
            } else if (at.kind === 'list' && step === String(at.items.length)) {
                make = () => at.items.push(wrapped(depth + 1));
            } else if (at.kind === 'list') {
                // A key added to a list makes it an array of both.
                return undefined;
            } else {
                want = 'mismatch';
            }
            const answer = answered(() => {
                file.put(steps, value(fresh));
            });
            if (answer === 'ok' && want === 'ok') {
                make();
            }
            return [answer, want];
        }
    }
}

test('a run of edits holds what the model holds', () => {
    let edits = 0;
    for (let seed = 1; seed < 400; seed += 1) {
        const dice = new Dice(seed);
        let held = model(dice, 3);
        if (held.kind === 'list') {
            held = { kind: 'map', entries: [['list', held]] };
        }
        const text = `<?php\n\nreturn ${written(dice, held, '')};\n`;
        const file = Php.read(text);
        expect(file.get([])?.equals(value(held)), text).toBe(true);
        for (let count = dice.roll(12); count > 0; count -= 1) {
            const before = file.text;
            const steps = path(dice, held);
            const fresh = dice.chance(2)
                ? ({ kind: 'text', said: said(dice) } as const)
                : writtenOnly(model(dice, 1));
            const key = dice.pick(KEYS);
            const made = edit(dice, file, held, steps, key, fresh);
            if (made === undefined) {
                continue;
            }
            const [answer, want] = made;
            expect(answer, `${JSON.stringify(steps)} ${key}\n${before}\n${file.text}`).toBe(want);
            if (answer === 'ok') {
                edits += 1;
            } else {
                expect(file.text).toBe(before);
            }
            expect(
                file.get([])?.equals(value(held)),
                `${JSON.stringify(steps)} ${key}\n${before}\n${file.text}`,
            ).toBe(true);
            expect(Php.read(file.text).get([])?.equals(value(held))).toBe(true);
        }
    }
    expect(edits).toBeGreaterThan(200);
});
