// The one way a package runs its vectors. Each package says how its inputs are
// answered, in `test/answer.ts`, and everything around that is here, for Node and
// for workerd alike.

// By their sources, as `engines.ts` takes bytes: Node runs a tool as it is written, and the tools
// are no package that could find bytes or http by its name.
import { byUnits } from '../shared/src/index.ts';
import { fromBase64, fromHex } from '../encoding/src/index.ts';
import { HeaderError } from '../http/src/index.ts';

/** A vector, without its seams. */
export interface Vector {
    readonly path: string;
    readonly input: Fields;
    readonly expect: unknown;
}

/** The fields of an object of a vector. */
export type Fields = Readonly<Record<string, unknown>>;

/** What a component answers for an input. It throws what the component throws. */
export type Answer = (input: Fields) => unknown;

/**
 * The places a refusal names beside its kind, under the keys its component's vectors expect, as
 * `schedule` names the field of an expression. A component whose vectors expect none has none.
 */
export type Places = (error: unknown) => Readonly<Record<string, unknown>>;

/**
 * The places http's refusal of a header names beside its kind, as `http`'s vectors write one: the
 * byte of the header that cannot be written as one. Every package that makes a request answers it
 * so; any other refusal names none here.
 */
export function headerPlaces(error: unknown): Readonly<Record<string, unknown>> {
    return error instanceof HeaderError ? { at: error.at } : {};
}

/**
 * The places a refusal of an answer too long names beside its kind, as the vectors of every
 * component that reads an answer within a bound write them: the most bytes of it that were read, as
 * `most_bytes`, where the refusal names them. Any other refusal names none.
 */
export function mostBytesPlaces(error: unknown): Readonly<Record<string, unknown>> {
    const { mostBytes } = (error ?? {}) as { readonly mostBytes?: unknown };
    return mostBytes === undefined ? {} : { most_bytes: mostBytes };
}

/**
 * The places a refusal names under `names`, each where the refusal sets it, as a reader of lines
 * names the line a refusal is on: a refusal of the whole text is on none, and its vector leaves the
 * key out rather than writing it as `null`.
 */
export function placesNamed(...names: readonly string[]): Places {
    return (error) => {
        const named = error as Readonly<Record<string, unknown>>;
        return Object.fromEntries(
            names.filter((name) => named[name] !== undefined).map((name) => [name, named[name]]),
        );
    };
}

/**
 * The components whose vectors have a seam, `<>`, in a text that may hold a credential's shape, to
 * keep a secret scanner from reading it, as `vectors/README.md` names them. In every other
 * component a `<>` is what it is.
 */
const SEAMED: ReadonlySet<unknown> = new Set(['forge', 'oauth', 'openid', 'redact', 'webhook']);

/** The vector `text` is, without its seams where its component has them. */
export function vector(path: string, text: string): Vector {
    // What is no object has no component, and `fields` refuses it.
    const read = JSON.parse(text) as { readonly component?: unknown } | null;
    const seamed = SEAMED.has(read?.component);
    const { input, expect } = fields(seamed ? JSON.parse(text.replaceAll('<>', '')) : read, [
        'component',
        'case',
        'input',
        'expect',
    ]);
    return { path, input: fields(input), expect };
}

/** `value` as an object that has no field but `known`, if those are given. */
export function fields(value: unknown, known?: readonly string[]): Fields {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
        throw new TypeError(`${JSON.stringify(value)} is no object`);
    }
    const unknown = Object.keys(value).filter((name) => known?.includes(name) === false);
    if (unknown.length > 0) {
        throw new TypeError(`this runner does not know how to answer ${unknown.join(', ')}`);
    }
    return value as Fields;
}

/** `value` as a list, which is empty where it was left out. */
export function list(value: unknown): readonly unknown[] {
    const held = value ?? [];
    if (!Array.isArray(held)) {
        throw new TypeError(`${JSON.stringify(value)} is no list`);
    }
    return held;
}

/** `value` as a text. */
export function text(value: unknown): string {
    if (typeof value !== 'string') {
        throw new TypeError(`${JSON.stringify(value)} is no text`);
    }
    return value;
}

/** `value` as a number. */
export function number(value: unknown): number {
    if (typeof value !== 'number') {
        throw new TypeError(`${JSON.stringify(value)} is no number`);
    }
    return value;
}

/** The bytes `value` writes in standard base64 with its padding, as {@link hexBytes} reads hex. */
export function base64Bytes(value: unknown): Uint8Array<ArrayBuffer> {
    const read = fromBase64(text(value));
    if (read === undefined) {
        throw new TypeError(`${JSON.stringify(value)} is no base64`);
    }
    return read;
}

/**
 * The bytes `value` writes as hexadecimal digits, read as encoding's `fromHex` reads them: a vector
 * whose hex is odd or holds anything but digits fails, rather than answering for other bytes.
 */
export function hexBytes(value: unknown): Uint8Array<ArrayBuffer> {
    const read = fromHex(text(value));
    if (read === undefined) {
        throw new TypeError(`${JSON.stringify(value)} is no hexadecimal`);
    }
    return read;
}

/** `value` as a text, where it was not left out. */
export function optional(value: unknown): string | undefined {
    return value === undefined ? undefined : text(value);
}

/**
 * `vectors`, each with the kind of case its place says it is in its input, as `kind`, which its
 * component's answer reads: the first directory of its place, or the first `depth` of them where
 * the component's kinds are told by more, as `depth` says of each place. A vector whose input has
 * a `kind` of its own is refused, since its place would silently take that one's place.
 */
export function kinded(
    vectors: readonly Vector[],
    depth: number | ((path: string) => number) = 1,
): Vector[] {
    return vectors.map((vector) => {
        const deep = typeof depth === 'number' ? depth : depth(vector.path);
        const kind = vector.path.split('/').slice(0, deep).join('/');
        if (Object.hasOwn(vector.input, 'kind')) {
            throw new Error(`${vector.path} has a kind of its own, which its place would replace`);
        }
        return { ...vector, input: { ...vector.input, kind } };
    });
}

/**
 * What hands out the bytes the hex `drawn` writes, in order, as many as each buffer it fills
 * holds, and throws once fewer are left, as a source that gives none does: the random bytes a
 * vector says a message key and a salt were drawn from.
 */
export function drawing(drawn: string): (bytes: Uint8Array<ArrayBuffer>) => void {
    let left = hexBytes(drawn);
    return (asked) => {
        if (left.length < asked.length) {
            throw new RangeError('no more bytes were drawn');
        }
        asked.set(left.subarray(0, asked.length));
        left = left.slice(asked.length);
    };
}

/**
 * What went wrong with each vector that `answer` does not answer as expected, a refusal named by its
 * kind and the places `places` reads of it.
 */
export async function failures(
    vectors: readonly Vector[],
    answer: Answer,
    places?: Places,
): Promise<string[]> {
    const failed: string[] = [];
    // One after another: an answer may lean on what an earlier one left behind.
    for (const { path, input, expect } of vectors) {
        const answered = await outcome(answer, input, places);
        if (sorted(answered) !== sorted(expect)) {
            failed.push(`${path}\n  expected ${sorted(expect)}\n  answered ${sorted(answered)}`);
        }
    }
    return failed;
}

async function outcome(
    answer: Answer,
    input: Fields,
    places: Places | undefined,
): Promise<unknown> {
    try {
        return { ok: await answer(input) };
    } catch (error) {
        // An error without a kind is none of the component's, and no vector expects it.
        const { kind } = error as { readonly kind?: unknown };
        return kind === undefined ? { thrown: String(error) } : { error: kind, ...places?.(error) };
    }
}

/**
 * `vectors` as a text that `received` reads back as they are, to hand them to a runtime that reads
 * no file. JSON writes a negative zero as `0`, and a vector may ask what `-0` answers, so each one is
 * written as a text that no text of the vectors is, and the text names it.
 */
export function sent(vectors: readonly Vector[]): string {
    const plain = JSON.stringify(vectors);
    let zero = 'negative zero';
    while (plain.includes(JSON.stringify(zero))) {
        zero += '!';
    }
    return JSON.stringify({ zero, vectors }, (_, held: unknown) =>
        Object.is(held, -0) ? zero : held,
    );
}

/** The vectors `sent` wrote in `text`, each negative zero among them read back as one. */
export function received(text: string): Vector[] {
    const { zero } = JSON.parse(text) as { readonly zero: string };
    const { vectors } = JSON.parse(text, (_, held: unknown) => (held === zero ? -0 : held)) as {
        readonly vectors: Vector[];
    };
    return vectors;
}

/** `value` as JSON whose fields are in one order, since theirs says nothing. */
export function sorted(value: unknown): string {
    return JSON.stringify(value, (_, held: unknown) =>
        typeof held === 'object' && held !== null && !Array.isArray(held)
            ? // By the units of UTF-16 of each key.
              Object.fromEntries(
                  Object.keys(held)
                      .sort(byUnits)
                      .map((key) => [key, (held as Fields)[key]]),
              )
            : held,
    );
}
