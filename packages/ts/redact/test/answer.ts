import { described, nest, nesting, repeat, repeated, same } from '../../tools/nesting.ts';
import { type Fields, fields, list, optional, sorted, text } from '../../tools/vectors.ts';
import {
    type KeySet,
    type Keys,
    type Options,
    type Report,
    type Shape,
    Redactor,
} from '../src/index.ts';

const bytes = (given: string) => new TextEncoder().encode(given);
const SETS: readonly unknown[] = ['credentials', 'private_content', 'settings'];

/** What this package answers for the `input` of a vector, and what it checks beside the answer. */
export function answer(input: Fields): unknown {
    fields(input, [
        'rules',
        'text',
        'value',
        'nested',
        'repeated',
        'pieces',
        'longest_line',
        'lines',
    ]);
    const redactor = redactorOf(input['rules']);
    if ('value' in input) {
        return valued(redactor, input['value']);
    }
    if ('nested' in input) {
        const given = nesting(input['nested']);
        const { value, report } = redacted(redactor, nest(given));
        return { nested: described(given, value), report };
    }
    if ('repeated' in input) {
        const { value, report } = redacted(redactor, repeat(input['repeated']));
        return { repeated: repeated(value), report };
    }
    if ('text' in input) {
        return texted(redactor, text(input['text']));
    }
    if ('pieces' in input) {
        const longestLine = input['longest_line'] as number | undefined;
        const pieces = list(input['pieces']).map((piece) => bytes(text(piece)));
        const answer = streamed(redactor, pieces, longestLine);
        if (longestLine !== undefined) {
            // The longest line is a whole number of bytes, whatever follows its point.
            same(streamed(redactor, pieces, longestLine + 0.5), answer, 'half a byte counts');
        }
        return answer;
    }
    const lines = list(input['lines']).map(text);
    if (lines.length === 0) {
        throw new TypeError('there is nothing to redact');
    }
    return lines.filter((line) => redactor.text(line) !== line);
}

const made = new Map<string, Redactor>();

/** The redactor of `given`, made once: most vectors have the rules that ship. */
function redactorOf(given: unknown = {}): Redactor {
    const name = sorted(given);
    const redactor = made.get(name) ?? new Redactor(rules(fields(given)));
    made.set(name, redactor);
    return redactor;
}

/** A value too deep to write out, described: `value` within `levels` lists or objects. */
/** What `redactor` answers for `given`, which is the same where what it answers is given again. */
function redacted(redactor: Redactor, given: unknown): Answered {
    const report: Report = new Map();
    const value = redactor.value(given, report);
    const again: Report = new Map();
    same(redactor.value(value, again), value, 'twice is not once');
    same(again.size, 0, 'a second time reports something');
    return { value, report: reported(report) };
}

interface Answered {
    readonly value: unknown;
    readonly report: Record<string, number>;
}

function valued(redactor: Redactor, given: unknown): Answered {
    const before = JSON.stringify(given);
    const answer = redacted(redactor, given);
    same(JSON.stringify(given), before, 'what was given is changed');
    // A vector is JSON, and JavaScript holds the same value in more ways than JSON writes.
    for (const [spelled, how] of [
        [shared(given, new Map()), 'with its equal parts one object'],
        [asked(given), 'behind a toJSON'],
    ] as const) {
        const other: Report = new Map();
        const answered = { value: redactor.value(spelled, other), report: reported(other) };
        same(answered, answer, `it is answered otherwise ${how}`);
    }
    return answer;
}

/** `value` with every list and object that is written the same as an earlier one being that one. */
function shared(value: unknown, seen: Map<string, unknown>): unknown {
    if (typeof value !== 'object' || value === null) {
        return value;
    }
    const copy: unknown = Array.isArray(value)
        ? value.map((item) => shared(item, seen))
        : Object.fromEntries(
              Object.entries(value).map(([name, held]) => [name, shared(held, seen)]),
          );
    const written = JSON.stringify(copy);
    const first = seen.get(written) ?? copy;
    seen.set(written, first);
    return first;
}

/** `value` with each part of it what a `toJSON` answers. */
function asked(value: unknown): unknown {
    const inner: unknown =
        typeof value !== 'object' || value === null
            ? value
            : Array.isArray(value)
              ? value.map(asked)
              : Object.fromEntries(
                    Object.entries(value).map(([name, held]) => [name, asked(held)]),
                );
    return { toJSON: () => inner };
}

/**
 * `report` as an object, refused where its rules are not in the order of their names by their bytes
 * of UTF-8, which is the order the Rust crate's report has.
 */
function reported(report: Report): Record<string, number> {
    const names = Array.from(report.keys());
    const inOrder = names.toSorted((one, other) => {
        const [a, b] = [bytes(one), bytes(other)];
        const at = a.findIndex((byte, index) => byte !== b[index]);
        return at < 0 ? a.length - b.length : Number(a[at]) - (b[at] ?? -1);
    });
    same(names, inOrder, 'the rules of a report are not in the order of their names');
    return Object.fromEntries(report);
}

function texted(redactor: Redactor, given: string): unknown {
    const report: Report = new Map();
    const once = redactor.text(given, report);
    const again: Report = new Map();
    same(redactor.text(once, again), once, 'twice is not once');
    same(again.size, 0, 'a second time reports something');
    return { text: once, report: reported(report) };
}

/** Refuses a vector whose text is answered otherwise where it arrives in two pieces. */
export function cut(input: Fields, step = 1): void {
    const redactor = redactorOf(input['rules']);
    const given = text(input['text']);
    const answer = texted(redactor, given);
    const all = bytes(given);
    for (let at = 0; at <= all.length; at += step) {
        const pieces = streamed(redactor, [all.subarray(0, at), all.subarray(at)]);
        same(pieces, answer, `cut at ${at}`);
    }
}

function streamed(redactor: Redactor, pieces: readonly Uint8Array[], longestLine?: number) {
    const stream = redactor.stream({ longestLine });
    const out = [...pieces.map((piece) => stream.push(piece)), stream.finish()];
    const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(
        Uint8Array.from(out.flatMap((part) => Array.from(part))),
    );
    return { text, report: reported(stream.report) };
}

function rules(given: Fields): Options {
    fields(given, ['marker', 'keys', 'shapes', 'known']);
    return {
        marker: optional(given['marker']),
        keys: given['keys'] === undefined ? undefined : keys(fields(given['keys'])),
        shapes: given['shapes'] === undefined ? undefined : list(given['shapes']).map(shape),
        known: list(given['known']).map((known) => {
            const { value, name } = fields(known, ['value', 'name']);
            return { value: text(value), name: optional(name) };
        }),
    };
}

function shape(given: unknown): Shape {
    const { name, pattern, proof } = fields(given, ['name', 'pattern', 'proof']);
    return { name: text(name), pattern: text(pattern), proof: optional(proof) };
}

function keys(given: Fields): Keys {
    fields(given, ['sets', 'named', 'holding', 'ending']);
    return {
        sets: list(given['sets']).map((set) => {
            if (!SETS.includes(set)) {
                throw new TypeError(`${text(set)} is no set of keys`);
            }
            return set as KeySet;
        }),
        named: list(given['named']).map(text),
        holding: list(given['holding']).map(text),
        ending: list(given['ending']).map(text),
    };
}
