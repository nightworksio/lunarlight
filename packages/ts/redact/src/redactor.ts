import { Secret } from '@nightworksio/lunarlight-secret';

import type { Engine, Options, Sighting, Stream } from './engine.ts';
import { type SecretValue, knownValues, longEnough } from './known.ts';
import { held, restored } from './json.ts';
import { type Report, inOrder } from './report.ts';
import { engine } from './wasm.ts';

/**
 * Removes credentials, by every rule it was made with at once. Nothing about it shows a known value.
 *
 * It is made with the engine that is in use when it is made: the wasm module where {@link useWasm}
 * was given one that matches this package, and the package's own code otherwise. The two answer the
 * same.
 */
export class Redactor {
    readonly #engine: Engine;
    readonly #options: Options;
    /**
     * The names of the known values this redactor does not look for, as each is shorter than
     * {@link Options.shortestKnown} says: `undefined` for one without a name, and never a value. Each
     * of them is shown wherever it is written, so a caller that finds any here warns of it, or refuses
     * to go on. Those with a replacement of their own come last.
     *
     * A blank value is none of them: a credential that was never set. Nor is one that a
     * {@link Learned} left out by its own length.
     */
    readonly leftOut: readonly (string | undefined)[];

    /**
     * @throws {@link RuleError} where the marker, its key, a replacement or a pattern cannot be used.
     * @throws RangeError where the shortest known value is not a whole number above 0.
     */
    constructor(options: Options = {}) {
        this.#engine = engine(options);
        this.#options = options;
        this.leftOut = longEnough(knownValues(options.known), options.shortestKnown).leftOut;
    }

    /**
     * A redactor of the same rules, leaving each of `handed` where it stands alone, as
     * {@link Options.handed} says: values the caller shows a person on purpose. None that this
     * redactor left before is left. It is made with the engine in use now, as a new one is.
     *
     * @throws {@link RuleError} of kind `known` where the values are too many to look for, or one
     * of them is neither a `Secret` nor a text.
     */
    handing(handed: readonly SecretValue[]): Redactor {
        return new Redactor({ ...this.#options, handed });
    }

    /**
     * `text` without what the rules match. What fired is added to `report`.
     *
     * The keys are looked for as text writes them: `password=…`, `client_secret: "…"`, a query, a form,
     * and JSON, also within a string. Use {@link value} for a document that can be parsed. It knows
     * where a value ends, and this has to read it.
     */
    text(given: string, report: Report = new Map()): string {
        const text = this.#engine.text(given, report);
        inOrder(report);
        return text;
    }

    /**
     * What {@link text} takes out of `given`: the text each marker it writes stands for, in the order
     * of the markers. A marker that was in `given` already stands for nothing taken, and is not among
     * them.
     *
     * A caller that finds a secret where it is written plainly, as a path or a query does, can then
     * look for the same value where it is not: echoed in a page, or in a header. The rules find it in
     * one place, and the value, made a known one, finds it in the others.
     */
    taken(given: string): Secret[] {
        return this.#engine.taken(given).map((value) => new Secret(value));
    }

    /**
     * Every secret the rules find in `given`, in the order they stand: what {@link taken} takes, told
     * without a part of it, so a check that refuses a recording or a log says what leaked and may be
     * read by anyone. A marker that was in `given` already is no secret.
     */
    scan(given: string): Sighting[] {
        return this.#engine.scan(given);
    }

    /**
     * `value`, which is JSON or becomes it, without whatever is under one of the keys, at any depth, and
     * what the rules over text match in every other string. What fired is added to `report`.
     *
     * What is under a key goes whole, a list or an object included: a client logs a header's value as a
     * list of one. A number or a boolean under any other key is left as it is.
     *
     * A value is read as `JSON.stringify` would write it: a `toJSON` is asked once, with the name it
     * is under, and what it answers is what is redacted and what a key's rule judges. Bytes and what
     * leads back to itself become the marker. What JSON cannot write, such as `undefined`, `NaN` or a
     * `bigint`, stays what it is unless it is under a key. An object that is reached twice is
     * redacted, and counted, each time it is reached.
     *
     * A value is read {@link MOST_DEPTH} lists and objects deep. A list or an object further down
     * becomes the marker whole, as `overlong` in a report. What is under a key goes by the key before
     * its depth is looked at.
     *
     * @throws {@link TooMany} where more than {@link MOST_VALUES} values would be read, each time an
     * object is reached counted again. `report` is then left as it was.
     */
    value(value: unknown, report: Report = new Map()): unknown {
        const engine = this.#engine;
        // Each name is asked about once a value: a name is mostly the same in every item of a list.
        const asked = new Map<string, boolean>();
        const given = held(value, (name) => {
            const keyed = asked.get(name) ?? engine.keyed(name);
            asked.set(name, keyed);
            return keyed;
        });
        const fired: Report = new Map();
        const out = engine.value(given.sent, fired);
        for (const [rule, times] of fired) {
            report.set(rule, (report.get(rule) ?? 0) + times);
        }
        inOrder(report);
        // The name a field came out under is asked for apart, and what fires in it was counted above.
        return restored(given, out, engine.marker, (name) => engine.text(name, new Map()));
    }

    /**
     * A stream that answers as {@link text} does, for text that arrives in pieces.
     *
     * `longestLine` is the longest line it reads whole, in bytes: a whole number that fits in 32 bits,
     * and what is given is read as one, the way `>>> 0` reads it. So `8.9` is 8, and what is no
     * number is 0, with which every line that is not empty is too long.
     *
     * @throws RangeError where the longest line is below zero, which is no length: read as one, it
     * would hold nothing, and that is asked for with 0.
     */
    stream(options: { readonly longestLine?: number | null | undefined } = {}): Stream {
        const longest = options.longestLine ?? undefined;
        if (longest !== undefined && longest < 0) {
            throw new RangeError(
                `a stream reads lines of 0 bytes or more whole, and ${String(longest)} is fewer`,
            );
        }
        return this.#engine.stream(longest === undefined ? undefined : longest >>> 0);
    }
}
