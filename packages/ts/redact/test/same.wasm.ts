// What JavaScript means beyond JSON is settled by the package before the module is asked, so the
// module's redactor answers what the package's own does for values JSON cannot write, and nothing
// about it shows a known value.
import { inspect } from 'node:util';

import { beforeAll, expect, test } from 'vitest';

import { built, counted } from '../../tools/module.ts';
import { type Options, type Report, Redactor, RuleError, useWasm } from '../src/index.ts';
import { TEXTS, VALUES, written } from './values.ts';

const module = await built('redact');
const count = counted(module);

/** A redactor of the package's own and one of the module, made from `options`. */
async function both(options: Options = {}): Promise<[Redactor, Redactor]> {
    await useWasm(undefined);
    const own = new Redactor(options);
    expect(await useWasm(count.module)).toBe(true);
    return [own, new Redactor(options)];
}

let own: Redactor;
let wasm: Redactor;

beforeAll(async () => {
    [own, wasm] = await both();
});

function same(value: () => unknown): void {
    const [ours, theirs] = [new Map(), new Map()] as [Report, Report];
    const before = count.calls();
    const answered = wasm.value(value(), theirs);
    expect(count.calls()).toBeGreaterThan(before);
    const expected = own.value(value(), ours);
    expect(answered).toStrictEqual(expected);
    expect(written(answered)).toBe(written(expected));
    expect(Object.fromEntries(theirs)).toEqual(Object.fromEntries(ours));
}

test.each(Object.entries(VALUES))('%s', (_, value) => {
    same(value);
});

test('text with half a character is what was given where nothing fired', () => {
    for (const text of TEXTS) {
        const [ours, theirs] = [new Map(), new Map()] as [Report, Report];
        expect(wasm.text(text, theirs)).toBe(own.text(text, ours));
        expect(theirs).toEqual(ours);
    }
});

test("a stream answers and reports as the package's own", () => {
    const encoder = new TextEncoder();
    const pieces = ['pass', 'word=hunter2\nAuthorization: Bearer abc', 'def\n'];
    const ours = own.stream({ longestLine: 30 });
    const theirs = wasm.stream({ longestLine: 30 });
    for (const piece of pieces) {
        expect(theirs.push(encoder.encode(piece))).toEqual(ours.push(encoder.encode(piece)));
        expect(theirs.report).toEqual(ours.report);
    }
    expect(theirs.finish()).toEqual(ours.finish());
    expect(theirs.report).toEqual(ours.report);
});

test('a rule that cannot be made is refused by the same kind', async () => {
    const refused: Options[] = [
        { marker: '' },
        { shapes: [{ name: 'a', pattern: '(?i)a' }] },
        { shapes: [{ name: 'a', pattern: 'b', proof: '(?i)c' }] },
    ];
    for (const options of refused) {
        await useWasm(undefined);
        const ours = caught(() => new Redactor(options));
        await useWasm(count.module);
        const theirs = caught(() => new Redactor(options));
        expect(theirs).toBeInstanceOf(RuleError);
        expect((theirs as RuleError).kind).toBe((ours as RuleError).kind);
        // The words are the same. Where in a pattern its fault is, the engines count each their own way.
        const said = (error: unknown) => (error as RuleError).message.replace(/ at \d+$/, '');
        expect(said(theirs)).toBe(said(ours));
    }
    expect(caught(() => new Redactor({ marker: 1 as unknown as string }))).toBeInstanceOf(
        TypeError,
    );
});

test('nothing of a redactor the module holds shows a known value', async () => {
    const secret = ['hun', 'ter', '2-wasm'].join('');
    const [, redactor] = await both({ known: [{ value: secret, name: 'DB' }] });
    const stream = redactor.stream();
    for (const shown of [redactor, stream]) {
        expect(inspect(shown, { showHidden: true, depth: Number.POSITIVE_INFINITY })).not.toContain(
            secret,
        );
        expect(JSON.stringify(shown)).not.toContain(secret);
    }
    expect(redactor.text(`a ${secret} b`)).toBe('a [REDACTED] b');
    const thrown = caught(() => new Redactor({ marker: '', known: [{ value: secret }] }));
    expect(inspect(thrown, { showHidden: true })).not.toContain(secret);
});

function caught(call: () => unknown): unknown {
    try {
        call();
    } catch (error) {
        return error;
    }
    throw new Error('nothing was thrown');
}
