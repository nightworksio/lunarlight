// What a span, a log record or a metric's point says of itself, each value passed through a redactor
// as it is set, so that what is kept can leave the process.

import { widthOf } from '@nightworksio/lunarlight-bytes';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

/**
 * What takes every credential out of what a span, a log record or a metric says before it is kept:
 * a redactor, which knows the application's secrets beside the rules that ship. The `Redactor` of
 * `@nightworksio/lunarlight-redact` is one as it is, and nothing here keeps a text that has not
 * passed through one.
 */
export interface Scrub {
    /** `text`, with every credential it holds taken out. */
    text(text: string): string;
    /**
     * `value`, with every credential it holds taken out: the value of a member whose key names a
     * credential goes whole, and a credential's shape in any other text is taken out.
     */
    value(value: unknown): unknown;
}

/**
 * A double, said as one: a number that is a whole one is told as a whole number unless it is said to
 * be a double so.
 */
export class Double {
    readonly value: number;

    constructor(value: number) {
        this.value = value;
    }
}

/**
 * The value of an attribute, one of the kinds OTLP carries: a text, `true` or `false`, a whole
 * number, or a double. A `bigint` is a whole number of 64 bits, as is a `number` that is a safe
 * integer; any other `number`, or one said as a {@link Double}, is a double.
 */
export type Value = string | boolean | bigint | number | Double;

/** A value as it is held: its kind, and what it holds. */
export type Held =
    | { readonly kind: 'text'; readonly value: string }
    | { readonly kind: 'bool'; readonly value: boolean }
    | { readonly kind: 'int'; readonly value: bigint }
    | { readonly kind: 'double'; readonly value: number };

const LEAST = -(2n ** 63n);
const MOST = 2n ** 63n - 1n;

/**
 * `value` as it is held.
 *
 * @throws RangeError where a `bigint` is past what 64 bits hold
 */
export function held(value: Value): Held {
    if (typeof value === 'string') {
        return { kind: 'text', value };
    }
    if (typeof value === 'boolean') {
        return { kind: 'bool', value };
    }
    if (typeof value === 'bigint') {
        if (value < LEAST || value > MOST) {
            throw new RangeError(
                `${value.toString()} is past what a whole number of 64 bits holds`,
            );
        }
        return { kind: 'int', value };
    }
    if (value instanceof Double) {
        return { kind: 'double', value: value.value };
    }
    return Number.isSafeInteger(value)
        ? { kind: 'int', value: BigInt(value) }
        : { kind: 'double', value };
}

/**
 * The name proto3's JSON writes a double that is no number by: `NaN`, `Infinity` or `-Infinity`;
 * none for one that is a number.
 */
export function unfinite(value: number): string | undefined {
    if (Number.isFinite(value)) {
        return undefined;
    }
    // A number writes itself by those names.
    return String(value);
}

/**
 * The value as the redactor reads it: a double that is no number as its name, which no rule takes
 * for a credential, and which goes whole under a credential's key as any value does.
 */
function json(value: Held): unknown {
    return value.kind === 'double' ? (unfinite(value.value) ?? value.value) : value.value;
}

/**
 * An attribute as it is kept: its key, and its value as the redactor left it, no longer than the
 * most a value holds. There is no way to make one but through a redactor, so every attribute a record
 * holds has passed through one. It shows its key and its value's kind.
 */
export class Attribute {
    /** Its key. */
    readonly key: string;
    readonly #value: Held;

    private constructor(key: string, value: Held) {
        this.key = key;
        this.#value = value;
    }

    /**
     * The attribute `key` of `value`, passed through `scrub` as the member of an object, so that the
     * value of a credential's key goes whole and a credential's shape in any other text is taken
     * out; a text then cut to its first `most` bytes of UTF-8, at a character's edge.
     *
     * A value the redactor leaves as it was is kept as it was given. One it changes is a text, the
     * one it wrote: a number under a credential's key is its marker.
     */
    static scrubbed(scrub: Scrub, key: string, value: Value, most: number): Attribute {
        const given = held(value);
        const sent = json(given);
        const out = scrub.value(Object.fromEntries([[key, sent]]));
        const left =
            typeof out === 'object' && out !== null && Object.hasOwn(out, key)
                ? (out as Readonly<Record<string, unknown>>)[key]
                : out;
        const kept: Held =
            left === sent
                ? given
                : { kind: 'text', value: typeof left === 'string' ? left : JSON.stringify(left) };
        return new Attribute(
            key,
            kept.kind === 'text' ? { kind: 'text', value: cut(kept.value, most) } : kept,
        );
    }

    /** Its value, as the redactor left it, as it is held. */
    held(): Held {
        return this.#value;
    }

    /** Its value, as the redactor left it: a whole number as a `bigint`, a double as a {@link Double}. */
    value(): Value {
        const value = this.#value;
        return value.kind === 'double' ? new Double(value.value) : value.value;
    }

    /** Whether `other` is the same attribute: the same key, and a value of the same kind and the same value. */
    equals(other: Attribute): boolean {
        const [one, two] = [this.#value, other.#value];
        // Each kind is held as a type of its own, so values of two kinds are never the same. A
        // double that is no number is the same as none, as Rust compares one.
        return this.key === other.key && one.value === two.value;
    }

    /** Its key and its value's kind: a value may be what a redactor has not seen yet. */
    toJSON(): string {
        return `${this.key}: ${this.#value.kind}`;
    }
}

inspectedAs(Attribute, 'Attribute', (attribute) => ({ shown: attribute.toJSON() }));

/**
 * `text`, passed through `scrub` and cut to its first `most` bytes, at a character's edge: a span's
 * name, the words of its status and a log record's body.
 */
export function scrubbedText(scrub: Scrub, text: string, most: number): string {
    return cut(scrub.text(text), most);
}

/**
 * Each of `told`, passed through `scrub` as {@link Attribute.scrubbed} says, at most `most` of them,
 * each key once, its last value kept; and how many more there were, which are counted and not kept.
 */
export function scrubbedAll(
    scrub: Scrub,
    told: Iterable<readonly [string, Value]>,
    most: number,
    mostValue: number,
): [Attribute[], number] {
    const kept: Attribute[] = [];
    let dropped = 0;
    for (const [key, value] of told) {
        dropped += set(kept, Attribute.scrubbed(scrub, key, value, mostValue), most);
    }
    return [kept, dropped];
}

/**
 * `attribute` set among `kept`, in place of the value its key held, or not where `kept` holds `most`
 * already: how many it dropped, one or none.
 */
export function set(kept: Attribute[], attribute: Attribute, most: number): number {
    const place = kept.findIndex((held) => held.key === attribute.key);
    if (place >= 0) {
        kept[place] = attribute;
        return 0;
    }
    if (kept.length < most) {
        kept.push(attribute);
        return 0;
    }
    return 1;
}

/** `text`, cut to its first `most` bytes of UTF-8 at the edge of a character. */
export function cut(text: string, most: number): string {
    let [end, bytes] = [0, 0];
    for (const character of text) {
        bytes += widthOf(Number(character.codePointAt(0)));
        if (bytes > most) {
            break;
        }
        end += character.length;
    }
    return text.slice(0, end);
}
